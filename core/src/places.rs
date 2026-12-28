//! Where things stand: a tree of places, to any depth. Room, bookcase and shelf, as the spreadsheets know them,
//! are written again from the tree each time it changes.
use crate::{catalog::{self, entity_get, rows}, desk, isbn, text, Error, Req, Res};
use rusqlite::{params, types::Value as Sql, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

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
    // a box of a move says more than where it stands
    crate::moving::tell(c)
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
    if let Some(w) = b.get("larghezza_cm") { widen(c, id, w)?; }
    // a house and a room hold shelves, not spines
    c.execute("UPDATE main.posizioni SET larghezza_cm = NULL WHERE id = ? AND tipo IN ('casa', 'stanza')", [id])?;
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
    // a box of a move that was going here goes nowhere now
    crate::moving::lost(c, id)?;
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
    // the boxes of a move that were going there, and what came from there, follow
    crate::moving::joined(c, keep, o)?;
    c.execute("DELETE FROM main.posizioni WHERE id = ?", [o])?;
    down(c, keep)
}

// ---- room on a shelf -----------------------------------------------------------

/// The columns of a place that say something only once somebody has measured it or checked it: left out until then, so that
/// the list of places is the one it was.
const LATER: [&str; 3] = ["larghezza_cm", "riscontro_il", "riscontro_esito"];
pub(crate) fn bare(x: &mut Value) { if let Some(o) = x.as_object_mut() { o.retain(|k, v| !(LATER.contains(&k.as_str()) && v.is_null())); } }

/// How many centimetres of spines a place holds: nothing takes the measure away.
pub fn widen(c: &Connection, id: i64, w: &Value) -> Res<()> {
    let wrong = || bad("Scrivi la larghezza in centimetri, maggiore di zero.", "larghezza_cm");
    let cm = match w {
        Value::Null => None,
        Value::String(s) if s.trim().is_empty() => None,
        Value::String(s) => Some(s.trim().replace(',', ".").parse::<f64>().map_err(|_| wrong())?),
        v => Some(v.as_f64().ok_or_else(wrong)?),
    };
    if cm.is_some_and(|n| !(n > 0.0 && n <= 10_000.0)) { return Err(wrong()); }
    let kind: String = c.query_row("SELECT tipo FROM posizioni WHERE id = ?", [id], |r| r.get(0)).optional()?.ok_or_else(|| Error::new(404, "Elemento non trovato."))?;
    if cm.is_some() && ["casa", "stanza"].contains(&kind.as_str()) { return Err(bad("Solo scaffali, mensole e scatole hanno una larghezza.", "larghezza_cm")); }
    c.execute("UPDATE main.posizioni SET larghezza_cm = ? WHERE id = ?", params![cm, id])?;
    Ok(())
}

/// On what an estimate stands: the measures written on the record, its pages, or only the kind of thing it is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How { Measures, Pages, Kind }
impl How { pub fn word(self) -> &'static str { match self { How::Measures => "misure", How::Pages => "pagine", How::Kind => "tipo" } } }
/// How thick an item is thought to be, in centimetres.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Thick { pub cm: f64, pub how: How }

const UNIT: &str = r#"(mm|cm|inch(?:es)?|in|pollici|"|″)"#;
fn factor(unit: &str) -> f64 { match unit.to_lowercase().as_str() { "mm" => 0.1, "cm" => 1.0, _ => 2.54 } }
/// The spine out of the measures of a record, in centimetres: of three measures the smallest. "21 x 14 x 2,5 cm",
/// "210×140×25 mm", "8.5 x 5.5 x 1 inches", "21 cm, 14 cm, 2 cm". One measure, or two, do not say how thick a thing is.
pub fn spine(s: &str) -> Option<f64> {
    let n = |x: &str| x.replace(',', ".").parse::<f64>().ok();
    let by = re!(&format!(r#"(?i)(\d+(?:[.,]\d+)?)\s*{UNIT}?\s*[x×*]\s*(\d+(?:[.,]\d+)?)\s*{UNIT}?\s*[x×*]\s*(\d+(?:[.,]\d+)?)\s*{UNIT}?"#));
    let mut found: Vec<(f64, Option<f64>)> = match by.captures(s) {
        Some(m) => {
            // "in" is also a word ("2 in brossura"): an inch only where no word follows
            let word = s[m.get(0)?.end()..].trim_start().chars().next().is_some_and(char::is_alphabetic);
            [1, 3, 5].iter().map(|i| Some((n(&m[*i])?, m.get(i + 1).filter(|u| !(word && *i == 5 && u.as_str().eq_ignore_ascii_case("in"))).map(|u| factor(u.as_str()))))).collect::<Option<_>>()?
        }
        // each measure with its unit, however they are set apart
        None => re!(r"(?i)(\d+(?:[.,]\d+)?)\s*(mm|cm)\b").captures_iter(s).filter_map(|m| Some((n(&m[1])?, Some(factor(&m[2]))))).collect(),
    };
    if found.len() != 3 { return None; }
    // a unit written once is of all three; with none, numbers no book reaches in centimetres are millimetres
    let all = found.iter().rev().find_map(|x| x.1).unwrap_or(if found.iter().any(|x| x.0 > 60.0) { 0.1 } else { 1.0 });
    found.iter_mut().for_each(|x| x.0 *= x.1.unwrap_or(all));
    let cm = found.iter().map(|x| x.0).fold(f64::INFINITY, f64::min);
    (0.1..=30.0).contains(&cm).then_some(cm)
}

/// Paper and covers in centimetres, by the words of `formato` (in the languages of the program): one page, and the two covers.
/// A leaf of the uncoated 80–90 g/m² paper most books are printed on is about 0,12 mm thick, so a page, one side of it, takes
/// 0,006 cm; the lighter paper of pocket editions about 0,005. Two covers of 250–300 g/m² card add about 0,1 cm; the two
/// boards of a hardback (2–3 mm each) with its endpapers about 0,6.
const BINDINGS: [(&[&str], f64, f64); 3] = [
    (&["rilegat", "cartonat", "rigida", "hardcover", "hardback", "relié", "gebunden", "tapa dura", "indbundet", "精装"], 0.006, 0.6),
    (&["tascabil", "pocket", "poche", "taschenbuch", "bolsillo", "butxaca", "mass market"], 0.005, 0.1),
    (&[], 0.006, 0.1),
];
/// What has no spine at all: a file.
const FILES: [&str; 5] = ["ebook", "e-book", "epub", "kindle", "digitale"];
/// What stands on a shelf when neither measures nor pages say how thick it is: (kind of item or nothing, words of `formato`,
/// centimetres). The first line that fits is the one; a word of up to three letters has to stand alone.
const SIZES: [(&str, &[&str], f64); 13] = [
    // a 7" single in its paper sleeve
    ("", &["45 giri", "7 pollici", "single"], 0.2),
    // a 12" record in its sleeve: a 33 cm cube of a bookcase for records holds 80–90 of them
    ("", &["lp", "33 giri", "vinil", "vinyl"], 0.4),
    // a cassette in its case: 109 × 70 × 17 mm
    ("", &["cassett", "mc"], 1.7),
    // a tape in its card sleeve: 187 × 103 × 25 mm
    ("", &["vhs"], 2.5),
    // the keep case of a DVD is 190 × 135 × 14 mm; that of a Blu-ray, 171 × 135 × 13 mm, is counted the same
    ("", &["dvd", "blu-ray", "bluray", "blu ray"], 1.4),
    // the jewel case of a CD is 142 × 125 × 10,4 mm
    ("", &["cd"], 1.0),
    // a record of which nothing else is known: as a CD, the thicker of the two that are common
    ("disco", &[], 1.0),
    // read aloud on one or two MP3 discs, in the case of a CD
    ("audiolibro", &[], 1.0),
    ("dvd", &[], 1.4),
    // a game for a console comes in a case like that of a film
    ("videogioco", &[], 1.4),
    // the square box of most board games is 29,5 × 29,5 × 7 cm
    ("gioco", &[], 7.0),
    // between a stapled issue of 32 pages (0,2–0,3 cm) and an album of about a hundred (0,7–0,8)
    ("fumetto", &[], 0.5),
    // who plans a library counts ten to twelve novels for every 30 cm of shelf
    ("", &[], 2.5),
];
/// Whether what is written of the format names one of these words.
fn names(format: &str, words: &[&str]) -> bool {
    words.iter().any(|w| if w.chars().count() <= 3 { format.split(|c: char| !c.is_alphanumeric()).any(|t| t == *w) } else { format.contains(w) })
}
/// How thick an item is thought to be, from a record as the catalogue gives it (`dimensioni`, `numero_pagine`, `formato`,
/// `tipo_media`): its measures when they can be read, else its pages and its binding, else what things of its kind take.
pub fn thick(b: &Value) -> Thick {
    let s = |k: &str| b[k].as_str().unwrap_or("");
    let (format, kind) = (s("formato").to_lowercase(), s("tipo_media"));
    if names(&format, &FILES) { return Thick { cm: 0.0, how: How::Kind }; }
    if let Some(cm) = spine(s("dimensioni")) { return Thick { cm, how: How::Measures }; }
    let pages = b["numero_pagine"].as_i64().or_else(|| s("numero_pagine").trim().parse().ok()).filter(|n| (1..=20_000).contains(n));
    // the pages of a booklet say nothing of the case it lies in
    if let Some(n) = pages.filter(|_| !["disco", "audiolibro", "dvd", "videogioco", "gioco"].contains(&kind) && !SIZES.iter().any(|x| !x.1.is_empty() && names(&format, x.1))) {
        let (_, page, covers) = BINDINGS.iter().find(|x| x.0.is_empty() || names(&format, x.0)).unwrap_or(&BINDINGS[2]);
        return Thick { cm: n as f64 * page + covers, how: How::Pages };
    }
    let cm = SIZES.iter().find(|x| (x.0.is_empty() || x.0 == kind) && (x.1.is_empty() || names(&format, x.1))).map_or(2.5, |x| x.2);
    Thick { cm, how: How::Kind }
}

/// What stands in a place: how many centimetres, of how many copies, and how many of each way of knowing.
#[derive(Default, Clone, Copy)]
struct Taken { cm: f64, copies: i64, how: [i64; 3] }
/// What stands in each place itself, copy by copy: a lost one stands nowhere, one that is lent keeps its room.
fn taken(c: &Connection, only: Option<i64>) -> Res<HashMap<i64, Taken>> {
    let (w, p) = match only { Some(i) => ("= ?1", vec![Sql::Integer(i)]), None => ("IS NOT NULL", vec![]) };
    let mut out: HashMap<i64, Taken> = HashMap::new();
    for x in rows(c, &format!("SELECT coalesce(k.posizione_id, l.posizione_id) AS posto, l.dimensioni, l.numero_pagine, l.formato, l.tipo_media, count(*) AS n FROM copie k JOIN libri l ON l.id = k.libro_id \
        WHERE l.deleted_at IS NULL AND l.is_desiderata = 0 AND k.stato <> 'persa' AND coalesce(k.posizione_id, l.posizione_id) {w} GROUP BY 1, l.id"), &p)? {
        let (t, n, o) = (thick(&x), x["n"].as_i64().unwrap_or(0), out.entry(x["posto"].as_i64().unwrap_or(0)).or_default());
        o.cm += t.cm * n as f64;
        o.copies += n;
        o.how[t.how as usize] += n;
    }
    Ok(out)
}
fn tenth(n: f64) -> f64 { (n * 10.0).round() / 10.0 }
fn told(width: Option<f64>, t: &Taken) -> Value {
    json!({ "larghezza_cm": width, "occupati_cm": tenth(t.cm), "liberi_cm": width.map(|w| tenth(w - t.cm)), "copie": t.copies, "misurate": t.how[How::Measures as usize], "dalle_pagine": t.how[How::Pages as usize], "dal_tipo": t.how[How::Kind as usize] })
}
/// How full a place is, about: the centimetres of what stands in it itself, and on what the count is based.
pub fn room(c: &Connection, id: i64) -> Res<Value> {
    let width: Option<f64> = c.query_row("SELECT larghezza_cm FROM posizioni WHERE id = ?", [id], |r| r.get(0)).optional()?.ok_or_else(|| Error::new(404, "Elemento non trovato."))?;
    let mut v = told(width, &taken(c, Some(id))?.remove(&id).unwrap_or_default());
    // the periodicals kept here take room too, and nothing says how much
    v["periodici"] = json!(c.query_row("SELECT (SELECT count(*) FROM emeroteca_testate WHERE posizione_id = ?1) + (SELECT count(*) FROM emeroteca_annate WHERE posizione_id = ?1) + (SELECT count(*) FROM emeroteca_fascicoli WHERE posizione_id = ?1)", [id], |r| r.get::<_, i64>(0))?);
    Ok(v)
}

/// Where an item would fit: the places with a width that have room for it, those kept for its genre first, then those
/// where other volumes of its series or other things of its author stand, then the others; each with the room it has.
/// `libro`: an item of the library; or `cm`; or what is known of something not in it yet (`dimensioni`, `numero_pagine`,
/// `formato`, `tipo_media`), with `genere` if any.
pub fn fit(c: &Connection, r: &Req) -> Res<Value> {
    let n = |k: &str| -> Res<Option<i64>> { if r.q(k).is_empty() { Ok(None) } else { r.q(k).parse().map(Some).map_err(|_| bad("Valore non valido.", k)) } };
    let book = n("libro")?.map(|i| catalog::get(c, i)).transpose()?;
    let t = match r.q("cm") {
        "" => thick(book.as_ref().unwrap_or(&json!({ "dimensioni": r.q("dimensioni"), "numero_pagine": r.q("numero_pagine"), "formato": r.q("formato"), "tipo_media": r.q("tipo_media") }))),
        s => Thick { cm: s.replace(',', ".").parse::<f64>().ok().filter(|n| *n >= 0.0 && *n <= 1000.0).ok_or_else(|| bad("Valore non valido.", "cm"))?, how: How::Measures },
    };
    let wide = rows(c, "SELECT id, tipo, percorso, genere_id, larghezza_cm FROM posizioni WHERE larghezza_cm IS NOT NULL", &[])?;
    let mut out = json!({ "cm": tenth(t.cm), "come": t.how.word(), "larghezze": wide.len(), "items": [] });
    if wide.is_empty() { return Ok(out); }
    let id = book.as_ref().and_then(|b| b["id"].as_i64()).unwrap_or(0);
    let ids = |sql: &str, p: &[Sql]| -> Res<HashSet<i64>> { Ok(rows(c, sql, p)?.iter().filter_map(|x| x["id"].as_i64()).collect()) };
    // the genre and the ones above it, as when a shelf is suggested for a new item
    let genre = book.as_ref().map_or(n("genere")?, |b| b["genere_id"].as_i64());
    let kept = match genre { Some(g) => ids("WITH RECURSIVE t(id, n) AS (SELECT ?1, 0 UNION ALL SELECT g.parent_id, n + 1 FROM generi g JOIN t ON g.id = t.id WHERE g.parent_id IS NOT NULL AND n < 9) SELECT id FROM t", &[Sql::Integer(g)])?, None => HashSet::new() };
    let near = |with: &str| ids(&format!("SELECT DISTINCT coalesce(k.posizione_id, x.posizione_id) AS id FROM libri x JOIN copie k ON k.libro_id = x.id WHERE x.id <> ?1 AND x.deleted_at IS NULL AND x.is_desiderata = 0 AND k.stato <> 'persa' AND {with}"), &[Sql::Integer(id)]);
    let (series, author) = if id > 0 {
        (near("EXISTS (SELECT 1 FROM (SELECT collana_id FROM libri WHERE id = ?1 AND collana_id IS NOT NULL UNION SELECT collana_id FROM libri_collane WHERE libro_id = ?1) s WHERE s.collana_id = x.collana_id OR s.collana_id IN (SELECT collana_id FROM libri_collane WHERE libro_id = x.id))")?,
            near("EXISTS (SELECT 1 FROM libri_autori a JOIN libri_autori o ON o.autore_id = a.autore_id WHERE a.libro_id = ?1 AND a.ruolo IN ('principale', 'co-autore') AND o.libro_id = x.id AND o.ruolo IN ('principale', 'co-autore'))")?)
    } else { (HashSet::new(), HashSet::new()) };
    let (full, here) = (taken(c, None)?, book.as_ref().and_then(|b| b["posizione_id"].as_i64()));
    let at: HashMap<i64, usize> = order(c)?.into_iter().enumerate().map(|(n, i)| (i, n)).collect();
    let mut items: Vec<(usize, usize, Value)> = wide.iter().filter_map(|p| {
        let (i, w) = (p["id"].as_i64()?, p["larghezza_cm"].as_f64()?);
        let mut v = told(Some(w), full.get(&i).unwrap_or(&Taken::default()));
        // where it stands already it takes its room: no need to say it fits there
        if Some(i) == here || w - full.get(&i).map_or(0.0, |x| x.cm) < t.cm { return None; }
        let why = if p["genere_id"].as_i64().is_some_and(|g| kept.contains(&g)) { "genere" } else if series.contains(&i) { "collana" } else if author.contains(&i) { "autore" } else { "" };
        v["id"] = json!(i); v["tipo"] = p["tipo"].clone(); v["percorso"] = p["percorso"].clone(); v["perche"] = json!(why);
        Some((["genere", "collana", "autore", ""].iter().position(|x| *x == why).unwrap_or(3), at.get(&i).copied().unwrap_or(usize::MAX), v))
    }).collect();
    items.sort_by_key(|x| (x.0, x.1));
    out["items"] = items.into_iter().map(|x| x.2).collect();
    Ok(out)
}

// ---- checking a shelf ----------------------------------------------------------

/// No shelf holds more, and no session of reading is longer.
const MOST: usize = 5000;
/// What stands in a place against what should, from the codes read there (ISBN or barcode, the code of a label, the one
/// written on a copy). Changes nothing. A code that names one copy is that copy; one that names an item is the first of
/// its copies not read yet, those that belong here before the others.
pub fn check(c: &Connection, id: i64, b: &Value) -> Res<Value> {
    let place = entity_get(c, "shelves", id)?;
    let codes: Vec<String> = b["codici"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).map(text::collapse).filter(|x| !x.is_empty()).collect();
    if codes.len() > MOST { return Err(Error::new(413, "Sono troppi codici insieme: leggine al massimo 5000.")); }
    // this place and whatever stands inside it
    let inside: HashSet<i64> = rows(c, "WITH RECURSIVE t(id) AS (SELECT ?1 UNION SELECT g.id FROM posizioni g JOIN t ON g.parent_id = t.id) SELECT id FROM t", &[Sql::Integer(id)])?.iter().filter_map(|x| x["id"].as_i64()).collect();
    let among = |l: &mut dyn Iterator<Item = i64>| l.map(|i| i.to_string()).collect::<Vec<_>>().join(",");
    let mut read: Vec<(String, Vec<i64>)> = vec![];
    let (mut unknown, mut times): (Vec<Value>, HashMap<String, i64>) = (vec![], HashMap::new());
    for code in &codes {
        match desk::find(c, code)? {
            Some(desk::Found::Copies(k)) => read.push((code.clone(), k.iter().filter_map(|x| x["copia_id"].as_i64()).collect())),
            // nothing of the library, or a place, or somebody's card
            _ => {
                let n = times.entry(code.to_lowercase()).or_insert(0);
                *n += 1;
                if *n > 1 { continue; }
                let isbn = isbn::typed(code).and_then(|i| { let v = isbn::variants(&i); v.1.or(v.0) });
                unknown.push(json!({ "codice": code, "isbn": isbn.is_some(), "da_aggiungere": isbn.or_else(|| isbn::normalize_ean(code)) }));
            }
        }
    }
    for u in &mut unknown { u["volte"] = json!(times[&u["codice"].as_str().unwrap_or("").to_lowercase()]); }
    let known = among(&mut read.iter().flat_map(|x| x.1.iter().copied()));
    let all = rows(c, &format!("SELECT k.id AS copia_id, k.numero, k.stato, l.id AS libro_id, l.titolo, l.copertina, l.tipo_media, l.copie_totali, coalesce(k.etichetta, printf('LIB-%06d-%d', l.id, k.numero)) AS codice, \
        (SELECT group_concat(nome, ', ') FROM (SELECT a.nome FROM libri_autori j JOIN autori a ON a.id = j.autore_id WHERE j.libro_id = l.id AND j.ruolo = 'principale' ORDER BY j.ordine)) AS autore, \
        coalesce(k.posizione_id, l.posizione_id) AS posizione_id, p.percorso, x.id AS prestito, coalesce(pe.nome, x.persona) AS persona, x.data_scadenza \
        FROM copie k JOIN libri l ON l.id = k.libro_id LEFT JOIN posizioni p ON p.id = coalesce(k.posizione_id, l.posizione_id) \
        LEFT JOIN prestiti x ON x.data_restituzione IS NULL AND (x.copia_id = k.id OR (x.copia_id IS NULL AND x.libro_id = l.id AND l.copie_totali = 1)) LEFT JOIN persone pe ON pe.id = x.persona_id \
        WHERE l.deleted_at IS NULL AND l.is_desiderata = 0 AND (k.id IN ({known}) OR coalesce(k.posizione_id, l.posizione_id) IN ({})) GROUP BY k.id ORDER BY in_ordine(p.percorso), l.posizione_progressiva IS NULL, l.posizione_progressiva, l.ordine_titolo, l.id, k.numero", among(&mut inside.iter().copied())), &[])?;
    let of: HashMap<i64, &Value> = all.iter().filter_map(|x| Some((x["copia_id"].as_i64()?, x))).collect();
    let here = |i: &i64| of.get(i).and_then(|x| x["posizione_id"].as_i64()).is_some_and(|p| inside.contains(&p));
    // the codes that name one copy first: the others take what is left
    let (mut marked, mut twice): (Vec<i64>, Vec<(String, i64)>) = (vec![], vec![]);
    read.sort_by_key(|x| x.1.len() > 1);
    for (code, ids) in &read {
        let free: Vec<&i64> = ids.iter().filter(|i| !marked.contains(i) && of.contains_key(i)).collect();
        match free.iter().find(|i| here(i)).or(free.first()) { Some(i) => marked.push(**i), None => twice.push((code.clone(), ids.first().copied().unwrap_or(0))) }
    }
    // read more times than there are copies: once for each item, with how many times in all
    let mut doubles: Vec<Value> = vec![];
    for (code, copy) in twice {
        let Some(k) = of.get(&copy) else { continue };
        if doubles.iter().any(|x| x["libro_id"] == k["libro_id"]) { continue; }
        let times = read.iter().filter(|x| x.1.first().and_then(|i| of.get(i)).is_some_and(|o| o["libro_id"] == k["libro_id"])).count();
        doubles.push(json!({ "codice": code, "volte": times, "libro_id": k["libro_id"], "titolo": k["titolo"], "copie_totali": k["copie_totali"] }));
    }
    let (mut right, mut away, mut missing) = (vec![], vec![], vec![]);
    for k in &all {
        let i = k["copia_id"].as_i64().unwrap_or(0);
        let mut k = k.clone();
        match (marked.contains(&i), here(&i)) {
            (true, true) => right.push(k),
            (true, false) => away.push(k),
            // a copy known to be lost is not looked for again
            (false, true) if k["stato"] != "persa" => { k["altre"] = json!([]); missing.push(k) }
            _ => {}
        }
    }
    // where else to look for what is missing: the other copies of the same item, wherever they stand
    let others = rows(c, &format!("SELECT k.id AS copia_id, k.libro_id, k.stato, coalesce(k.etichetta, printf('LIB-%06d-%d', k.libro_id, k.numero)) AS codice, p.percorso FROM copie k JOIN libri l ON l.id = k.libro_id \
        LEFT JOIN posizioni p ON p.id = coalesce(k.posizione_id, l.posizione_id) WHERE k.libro_id IN ({}) ORDER BY k.numero", among(&mut missing.iter().filter(|k| k["copie_totali"].as_i64() > Some(1)).filter_map(|k| k["libro_id"].as_i64()))), &[])?;
    for k in &mut missing {
        k["altre"] = others.iter().filter(|o| o["libro_id"] == k["libro_id"] && o["copia_id"] != k["copia_id"]).map(|o| json!({ "codice": o["codice"], "percorso": o["percorso"], "stato": o["stato"], "letta": marked.contains(&o["copia_id"].as_i64().unwrap_or(0)) })).collect();
    }
    let lent = missing.iter().filter(|k| !k["prestito"].is_null()).count();
    Ok(json!({ "posto": { "id": id, "percorso": place["percorso"], "tipo": place["tipo"] }, "letti": codes.len(),
        "conti": { "giusti": right.len(), "mancanti": missing.len() - lent, "in_prestito": lent, "fuori_posto": away.len(), "sconosciuti": unknown.len(), "doppi": doubles.len() },
        "giusti": right, "mancanti": missing, "fuori_posto": away, "sconosciuti": unknown, "doppi": doubles }))
}
/// The check is over: the place remembers the day and the counts. `ripristina` puts back what it remembered before.
pub fn conclude(c: &Connection, id: i64, b: &Value) -> Res<Value> {
    let before = c.query_row("SELECT riscontro_il, riscontro_esito FROM posizioni WHERE id = ?", [id], |r| Ok(json!({ "riscontro_il": r.get::<_, Option<String>>(0)?, "riscontro_esito": r.get::<_, Option<String>>(1)? }))).optional()?.ok_or_else(|| Error::new(404, "Elemento non trovato."))?;
    if let Some(old) = b.get("ripristina") {
        let day = old["riscontro_il"].as_str().filter(|d| catalog::is_date(d));
        c.execute("UPDATE main.posizioni SET riscontro_il = ?, riscontro_esito = ? WHERE id = ?", params![day, day.and(old["riscontro_esito"].as_str().filter(|s| serde_json::from_str::<Value>(s).is_ok_and(|v| v.is_object()))), id])?;
        return Ok(json!({}));
    }
    let mut v = check(c, id, b)?;
    c.execute("UPDATE main.posizioni SET riscontro_il = ?, riscontro_esito = ? WHERE id = ?", params![catalog::today(), v["conti"].to_string(), id])?;
    v["riscontro_il"] = json!(catalog::today());
    v["prima"] = before;
    Ok(v)
}
