//! What a scanned code is, and the two things done by scanning: lending and returning, and putting items on a shelf.
use crate::{catalog::{self, rows}, exemplars, isbn, people, text, Error, Res};
use rusqlite::{params, types::Value as Sql, Connection, OptionalExtension};
use serde_json::{json, Value};

/// What is printed on the label of a place.
pub fn place_code(id: i64) -> String { format!("POS-{id:06}") }

/// The codes given here, that nothing else may take.
pub fn ours(s: &str) -> bool { re!(r"(?i)\A(lib-\d+(-\d+)?|(pos|tes)-\d+)\z").is_match(s) }

pub enum Found { Person(i64), Place(i64), Copies(Vec<Value>) }

/// The code inside the address a QR code opens.
pub fn bare(s: &str) -> &str {
    let s = text::trim(s);
    s.split_once("#/c/").map_or(s, |(_, c)| c.split(['/', '?', '#', '&']).next().unwrap_or(""))
}

/// The copies that answer to a condition, each with who has it. Not the wishes, nor what is in the bin.
fn copies(c: &Connection, w: &str, p: &[Sql]) -> Res<Vec<Value>> {
    rows(c, &format!("SELECT k.id AS copia_id, k.numero, k.stato, k.libro_id, k.numero = (SELECT min(numero) FROM copie WHERE libro_id = l.id) AS prima, l.titolo, l.copertina, l.copie_totali, \
        coalesce(k.etichetta, printf('LIB-%06d-%d', l.id, k.numero)) AS codice, p.percorso, x.id AS prestito, x.persona_id, coalesce(pe.nome, x.persona) AS persona, x.data_scadenza \
        FROM copie k JOIN libri l ON l.id = k.libro_id LEFT JOIN posizioni p ON p.id = coalesce(k.posizione_id, l.posizione_id) \
        LEFT JOIN prestiti x ON x.data_restituzione IS NULL AND (x.copia_id = k.id OR (x.copia_id IS NULL AND x.libro_id = l.id AND l.copie_totali = 1)) LEFT JOIN persone pe ON pe.id = x.persona_id \
        WHERE l.deleted_at IS NULL AND l.is_desiderata = 0 AND ({w}) GROUP BY k.id ORDER BY l.id, k.numero LIMIT 200"), p)
}

pub fn find(c: &Connection, typed: &str) -> Res<Option<Found>> {
    let s = bare(typed);
    if s.is_empty() { return Ok(None); }
    if let Some(m) = re!(r"(?i)\A(lib|pos|tes)-(\d+)(?:-(\d+))?\z").captures(s) {
        let id: i64 = m[2].parse().unwrap_or(0);
        let there = |t: &str| -> Res<bool> { Ok(c.query_row(&format!("SELECT EXISTS (SELECT 1 FROM {t} WHERE id = ?)"), [id], |r| r.get(0))?) };
        return Ok(match (m[1].to_lowercase().as_str(), m.get(3)) {
            ("pos", None) => there("posizioni")?.then_some(Found::Place(id)),
            ("tes", None) => there("persone")?.then_some(Found::Person(id)),
            ("lib", n) => {
                let k = match n { Some(n) => copies(c, "l.id = ? AND k.numero = ?", &[Sql::Integer(id), Sql::Integer(n.as_str().parse().unwrap_or(0))])?, None => copies(c, "l.id = ?", &[Sql::Integer(id)])? };
                (!k.is_empty()).then_some(Found::Copies(k))
            }
            _ => None,
        });
    }
    let own = copies(c, "k.etichetta = ? COLLATE NOCASE", &[Sql::Text(s.into())])?;
    if !own.is_empty() { return Ok(Some(Found::Copies(own))); }
    let (a, b) = isbn::typed(s).map(|i| isbn::variants(&i)).unwrap_or_default();
    let b = b.or_else(|| isbn::normalize_ean(s));
    if a.is_none() && b.is_none() { return Ok(None); }
    let k = copies(c, "l.isbn10 = ?1 OR l.isbn13 = ?2 OR l.ean = ?2", &[a, b].map(|v| v.map_or(Sql::Null, Sql::Text)))?;
    Ok((!k.is_empty()).then_some(Found::Copies(k)))
}

/// Where a code leads: the item, the place or the person.
pub fn leads(c: &Connection, typed: &str) -> Res<Value> {
    Ok(match find(c, typed)? {
        Some(Found::Person(id)) => json!({ "tipo": "persona", "id": id }),
        Some(Found::Place(id)) => json!({ "tipo": "posto", "id": id }),
        Some(Found::Copies(k)) => json!({ "tipo": "libro", "id": k[0]["libro_id"], "altri": k.iter().any(|x| x["libro_id"] != k[0]["libro_id"]) }),
        None => return Err(Error::new(404, "Nessuna scheda ha questo codice.")),
    })
}

/// The copy asked for by number, or the ones a code says.
fn asked(c: &Connection, b: &Value) -> Res<Option<Found>> {
    match b["copia_id"].as_i64() {
        Some(i) => { let k = copies(c, "k.id = ?", &[Sql::Integer(i)])?; if k.is_empty() { Err(Error::new(404, "Copia non trovata.")) } else { Ok(Some(Found::Copies(k))) } }
        None => find(c, b["codice"].as_str().unwrap_or("")),
    }
}

/// One code read at the desk: a person begins, an item that is out comes back, one that is home goes to the person.
pub fn desk(c: &Connection, b: &Value) -> Res<Value> {
    let who = b["persona_id"].as_i64();
    let typed = b["codice"].as_str().unwrap_or("");
    let k = match asked(c, b)? {
        Some(Found::Person(id)) => return Ok(json!({ "tipo": "persona", "persona": people::get(c, id)? })),
        Some(Found::Place(_)) => return Err(Error::new(422, "Questa è l’etichetta di uno scaffale: leggi una tessera o un titolo da prestare.")),
        Some(Found::Copies(k)) => k,
        None => {
            let known: Option<i64> = c.query_row("SELECT id FROM persone WHERE chiave = ? AND chiave <> ''", [people::key(typed)], |r| r.get(0)).optional()?;
            return Ok(match known { Some(id) => json!({ "tipo": "persona", "persona": people::get(c, id)? }), None => json!({ "tipo": "ignoto", "codice": text::trim(typed) }) });
        }
    };
    let out: Vec<&Value> = k.iter().filter(|x| !x["prestito"].is_null()).collect();
    let home: Vec<&Value> = k.iter().filter(|x| x["prestito"].is_null() && x["stato"] != "persa").collect();
    let theirs: Vec<&Value> = out.iter().copied().filter(|x| who.is_some() && x["persona_id"].as_i64() == who).collect();
    let choose = |l: &[&Value]| json!({ "tipo": "scegli", "copie": l });
    // the copy this person has is the one they are bringing; without a person nothing goes out
    let back = match (theirs.len(), out.len()) { (1, _) => Some(theirs[0]), (0, 1) if who.is_none() || home.is_empty() => Some(out[0]), _ => None };
    if let Some(x) = back {
        let loan = x["prestito"].as_i64().unwrap_or(0);
        catalog::give_back(c, loan, &json!({}))?;
        return Ok(json!({ "tipo": "restituito", "prestito": loan, "copia": x, "attesa": crate::loans::next(c, x["libro_id"].as_i64().unwrap_or(0))? }));
    }
    if theirs.len() > 1 { return Ok(choose(&theirs)); }
    if out.len() > 1 && (who.is_none() || home.is_empty()) { return Ok(choose(&out)); }
    let Some(p) = who else { return Err(Error::new(409, "Titolo disponibile: per prestarlo leggi prima una tessera o scegli una persona.")) };
    match home[..] {
        [] => Err(Error::new(409, "Questa copia è segnata come persa.")),
        [x] => {
            let loan = catalog::lend(c, &json!({ "libro_id": x["libro_id"], "copia_id": x["copia_id"], "persona_id": p, "data_scadenza": b["data_scadenza"] }))?;
            Ok(json!({ "tipo": "prestato", "prestito": loan, "copia": x, "persona": people::get(c, p)?["nome"] }))
        }
        _ => Ok(choose(&home)),
    }
}

/// A return registered by mistake: the item is out again, as before.
pub fn reopen(c: &Connection, id: i64) -> Res<()> {
    let l = crate::diary::one(c, "prestiti", id)?;
    if l["data_restituzione"].is_null() { return Ok(()); }
    // out again only what is still here: an item not in the trash, with a copy at home for one more loan
    let book = l["libro_id"].as_i64().unwrap_or(0);
    catalog::get(c, book)?;
    exemplars::free(c, book, None)?;
    if let Some(k) = l["copia_id"].as_i64() { exemplars::free(c, book, Some(k))?; }
    c.execute("UPDATE main.prestiti SET data_restituzione = NULL, stato_rientro = NULL, nota_rientro = NULL, chiuso_il = NULL WHERE id = ?", [id])?;
    Ok(())
}

// ---- putting on a shelf ----------------------------------------------------------

type Where = (Option<i64>, Option<i64>);
/// Where a copy stands by itself: the first one by what its item says, the others by their own row.
fn stands(c: &Connection, copy: i64, first: bool) -> Res<Where> {
    Ok(c.query_row(if first { "SELECT l.posizione_id, l.posizione_progressiva FROM libri l JOIN copie k ON k.libro_id = l.id WHERE k.id = ?" } else { "SELECT posizione_id, NULL FROM copie WHERE id = ?" }, [copy], |r| Ok((r.get(0)?, r.get(1)?)))?)
}
fn put(c: &Connection, book: i64, copy: i64, first: bool, (shelf, n): Where) -> Res<()> {
    if first { c.execute("UPDATE main.libri SET posizione_id = ?, posizione_progressiva = ?, updated_at = datetime('now') WHERE id = ?", params![shelf, n, book])?; }
    else { c.execute("UPDATE main.copie SET posizione_id = ? WHERE id = ?", params![shelf, copy])?; }
    Ok(())
}
fn way(c: &Connection, id: Option<i64>) -> Res<Value> {
    Ok(match id { Some(i) => json!(c.query_row("SELECT percorso FROM posizioni WHERE id = ?", [i], |r| r.get::<_, String>(0)).optional()?), None => Value::Null })
}

/// One code read while putting things in order: a place is where the next ones go, an item goes there, after the others.
pub fn shelve(c: &Connection, b: &Value) -> Res<Value> {
    let k = match asked(c, b)? {
        Some(Found::Place(id)) => return Ok(json!({ "tipo": "posto", "posto": catalog::entity_get(c, "shelves", id)? })),
        Some(Found::Person(_)) => return Err(Error::new(422, "Questa è la tessera di una persona: leggi uno scaffale o un titolo da spostare.")),
        Some(Found::Copies(k)) => k,
        None => return Ok(json!({ "tipo": "ignoto", "codice": text::trim(b["codice"].as_str().unwrap_or("")) })),
    };
    let to = b["posizione_id"].as_i64().ok_or_else(|| Error::new(409, "Leggi prima l’etichetta di uno scaffale."))?;
    catalog::entity_get(c, "shelves", to)?;
    let [x] = &k[..] else { return Ok(json!({ "tipo": "scegli", "copie": k })) };
    let (book, copy, first) = (x["libro_id"].as_i64().unwrap_or(0), x["copia_id"].as_i64().unwrap_or(0), x["prima"] == 1);
    let was = stands(c, copy, first)?;
    let end = catalog::end_of(c, to)?;
    let now = (Some(to), first.then_some(if was.0 == Some(to) && was.1 == Some(end - 1) { end - 1 } else { end }));
    // the copies that stood with the first one have not moved with it
    let mut left: Vec<i64> = vec![];
    if first && was.0.is_some() && was.0 != Some(to) {
        left = c.prepare("SELECT id FROM copie WHERE libro_id = ? AND id <> ? AND posizione_id IS NULL")?.query_map([book, copy], |r| r.get(0))?.collect::<Result<_, _>>()?;
        for i in &left { c.execute("UPDATE main.copie SET posizione_id = ? WHERE id = ?", params![was.0, i])?; }
    }
    put(c, book, copy, first, now)?;
    let side = |(p, n): Where, w: Value| json!({ "posizione_id": p, "progressiva": n, "percorso": w });
    Ok(json!({ "tipo": "spostato", "mossa": { "copia_id": copy, "libro_id": book, "titolo": x["titolo"], "numero": x["numero"], "copie_totali": x["copie_totali"], "prima": first, "rimaste": left,
        // a copy with no place of its own stood with the first one
        "da": side(was, x["percorso"].clone()), "a": side(now, way(c, Some(to))?) } }))
}

/// Puts back what was moved, the last one first. What somebody has moved again meanwhile stays where it is.
pub fn back(c: &Connection, moves: &[Value]) -> Res<Value> {
    if moves.len() > 10_000 { return Err(Error::new(422, "Troppi elementi in una sola operazione.")); }
    let side = |v: &Value| (v["posizione_id"].as_i64(), v["progressiva"].as_i64());
    let (mut done, mut kept) = (0, vec![]);
    for m in moves.iter().rev() {
        let (copy, from, to) = (m["copia_id"].as_i64().unwrap_or(0), side(&m["da"]), side(&m["a"]));
        let now = copies(c, "k.id = ?", &[Sql::Integer(copy)])?;
        let there = |p: Option<i64>| -> Res<bool> { Ok(p.is_none() || way(c, p)?.is_string()) };
        let Some(x) = now.first().filter(|x| m["prima"] == (x["prima"] == 1)) else { kept.push(m["titolo"].clone()); continue };
        let (book, first) = (x["libro_id"].as_i64().unwrap_or(0), x["prima"] == 1);
        if stands(c, copy, first)? != to || !there(from.0)? { kept.push(m["titolo"].clone()); continue; }
        put(c, book, copy, first, from)?;
        for i in m["rimaste"].as_array().into_iter().flatten().filter_map(Value::as_i64) { c.execute("UPDATE main.copie SET posizione_id = NULL WHERE id = ? AND libro_id = ? AND posizione_id IS ?", params![i, book, from.0])?; }
        done += 1;
    }
    Ok(json!({ "rimessi": done, "lasciati": kept }))
}
