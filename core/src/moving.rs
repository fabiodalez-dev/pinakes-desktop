//! Moving house: boxes filled by reading codes, the paper to stick on them, the day they arrive, and everything back
//! on a shelf. A box is a place like the others, so what is in it is what stands there; the rows of the move remember
//! where each thing came from. Nothing is ever taken out of the library here.
use crate::{catalog::{self, entity_get, rows}, desk::{self, Found}, labels::{self, Line}, places, routes::tx, text, words::Words, App, Error, Reply, Req, Res};
use rusqlite::{params, types::Value as Sql, Connection, OptionalExtension};
use serde_json::{json, Value};

fn gone() -> Error { Error::new(404, "Elemento non trovato.") }
fn bad(msg: &str, field: &str) -> Error { Error::new(422, msg).with(json!({ "field": field })) }
fn list(b: &Value, k: &str) -> Vec<i64> { b[k].as_array().into_iter().flatten().filter_map(Value::as_i64).collect() }
fn is(c: &Connection, sql: &str, p: &[Sql]) -> Res<bool> { Ok(c.query_row(sql, rusqlite::params_from_iter(p), |r| r.get(0))?) }

/// What goes into a box: the item, its copy, and the centimetres it takes there.
type Volume = (i64, i64, f64);
/// The label of a box: its number, the lines around it, each with whether it is bold and its share of the height, and the code under them.
pub(crate) type Sticker = (i64, Vec<(String, bool, f32)>, String);

const FIRST: &str = "k.numero = (SELECT min(numero) FROM main.copie WHERE libro_id = l.id)";
const WHO: &str = "(SELECT group_concat(nome, ', ') FROM (SELECT a.nome FROM libri_autori j JOIN autori a ON a.id = j.autore_id WHERE j.libro_id = l.id AND j.ruolo IN ('principale', 'co-autore') ORDER BY j.ordine))";
/// The copies that stand in the place `?1`: those said to be there, and those that stay with the first one of their item.
/// From the items of the place to their copies, in this order: nearly every copy has no place of its own.
const INSIDE: &str = "(SELECT k.id, k.libro_id FROM main.libri l CROSS JOIN main.copie k ON k.libro_id = l.id AND k.posizione_id IS NULL WHERE l.posizione_id = ?1 UNION ALL SELECT id, libro_id FROM main.copie WHERE posizione_id = ?1)";
/// What is in a box now, for who looks: not what is in the bin.
const LEFT: &str = "(SELECT count(*) FROM traslochi_voci v JOIN libri l ON l.id = v.libro_id AND l.deleted_at IS NULL WHERE v.scatola_id = s.id AND v.tolta IS NULL)";
fn a_box() -> String {
    format!("SELECT s.id, s.trasloco_id, s.numero, s.posizione_id, s.destinazione, s.destinazione_id, coalesce(d.percorso, s.destinazione) AS dove, s.chiusa, s.arrivata, s.svuotata, {LEFT} AS dentro, \
        (SELECT count(*) FROM traslochi_voci v JOIN libri l ON l.id = v.libro_id AND l.deleted_at IS NULL WHERE v.scatola_id = s.id) AS messi FROM main.traslochi_scatole s LEFT JOIN main.posizioni d ON d.id = s.destinazione_id")
}
/// One thing in a box. `da_percorso` is empty when it had no place, and nothing when nobody knows where it stood;
/// `torna` says whether there is somewhere to take it back to.
fn a_row() -> String {
    format!("SELECT v.id, v.scatola_id, v.libro_id, v.copia_id, v.tolta, v.da_posizione_id, v.da_progressiva, coalesce(p.percorso, v.da_percorso) AS da_percorso, (v.da_posizione_id IS NOT NULL OR coalesce(v.da_percorso = '', 0)) AS torna, \
        l.titolo, l.copertina, l.copie_totali, k.numero, {WHO} AS autore FROM traslochi_voci v JOIN libri l ON l.id = v.libro_id AND l.deleted_at IS NULL LEFT JOIN copie k ON k.id = v.copia_id LEFT JOIN posizioni p ON p.id = v.da_posizione_id")
}

// ---- the places of a move --------------------------------------------------------

/// Wherever the place of an item is shown, a box says that it is one, of which move, and where it is going. Called
/// whenever the ways are written again, and whenever a box changes.
pub(crate) fn tell(c: &Connection) -> Res<()> {
    if !is(c, "SELECT EXISTS (SELECT 1 FROM main.traslochi_scatole WHERE posizione_id IS NOT NULL)", &[])? { return Ok(()); }
    let w = Words::of(c)?;
    // one statement for all the boxes, and written only where it says something else
    c.execute("UPDATE main.posizioni AS p SET percorso = x.said FROM (SELECT s.posizione_id AS id, replace(replace(replace(CASE WHEN coalesce(d.percorso, s.destinazione, '') = '' THEN ?1 ELSE ?2 END, '{n}', s.numero), '{t}', t.nome), '{d}', coalesce(d.percorso, s.destinazione, '')) AS said \
        FROM main.traslochi_scatole s JOIN main.traslochi t ON t.id = s.trasloco_id LEFT JOIN main.posizioni d ON d.id = s.destinazione_id WHERE s.posizione_id IS NOT NULL) x WHERE p.id = x.id AND p.percorso IS NOT x.said",
        params![w.say("Nella scatola {n} · trasloco «{t}»"), w.say("Nella scatola {n} · trasloco «{t}» · destinazione: {d}")])?;
    Ok(())
}
/// A place is taken away: a box that was going there goes nowhere now, and says so.
pub(crate) fn lost(c: &Connection, place: i64) -> Res<()> {
    if c.execute("UPDATE main.traslochi_scatole SET destinazione_id = NULL WHERE destinazione_id = ?", [place])? > 0 { tell(c)?; }
    Ok(())
}
/// Two places become one: the boxes that were going to the one go to the other, and what came from it goes back there.
pub(crate) fn joined(c: &Connection, keep: i64, o: i64) -> Res<()> {
    c.execute("UPDATE main.traslochi_scatole SET destinazione_id = ?1 WHERE destinazione_id = ?2", [keep, o])?;
    c.execute("UPDATE main.traslochi_voci SET da_posizione_id = ?1 WHERE da_posizione_id = ?2", [keep, o])?;
    Ok(())
}

/// A name nothing else has beside it: a move of years ago, or a place made by hand, may have taken it.
fn free(c: &Connection, up: Option<i64>, kind: &str, name: &str) -> Res<String> {
    for i in 1..1000 {
        let n = if i == 1 { name.to_string() } else { format!("{name} ({i})") };
        if !c.query_row("SELECT EXISTS (SELECT 1 FROM main.posizioni WHERE parent_id IS ? AND tipo = ? AND nome = ?)", params![up, kind, n], |r| r.get::<_, bool>(0))? { return Ok(n); }
    }
    Err(Error::new(409, "Esiste già un elemento con questo nome."))
}
/// The place the boxes of a move stand in, made again if somebody took it away.
fn room(c: &Connection, t: i64) -> Res<i64> {
    let (name, at): (String, Option<i64>) = c.query_row("SELECT nome, posizione_id FROM main.traslochi WHERE id = ?", [t], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.ok_or_else(gone)?;
    if let Some(p) = at { return Ok(p); }
    let name = free(c, None, "stanza", &Words::of(c)?.say("Trasloco «{t}»").replace("{t}", &name))?;
    let p = places::save(c, None, &json!({ "nome": name, "tipo": "stanza" }))?;
    c.execute("UPDATE main.traslochi SET posizione_id = ? WHERE id = ?", params![p, t])?;
    Ok(p)
}
/// The place that is a box, made again like the one above.
fn place_of(c: &Connection, s: i64) -> Res<i64> {
    let (t, n, at): (i64, i64, Option<i64>) = c.query_row("SELECT trasloco_id, numero, posizione_id FROM main.traslochi_scatole WHERE id = ?", [s], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?.ok_or_else(gone)?;
    if let Some(p) = at { return Ok(p); }
    let up = room(c, t)?;
    let name = free(c, Some(up), "scatola", &Words::of(c)?.say("Scatola {n}").replace("{n}", &n.to_string()))?;
    let p = places::save(c, None, &json!({ "nome": name, "tipo": "scatola", "parent_id": up }))?;
    c.execute("UPDATE main.traslochi_scatole SET posizione_id = ? WHERE id = ?", params![p, s])?;
    tell(c)?;
    Ok(p)
}
/// Whether nothing that is still in the library stands in a place, nor another place.
fn bare(c: &Connection, p: i64) -> Res<bool> {
    is(c, "SELECT NOT EXISTS (SELECT 1 FROM main.libri WHERE posizione_id = ?1 AND deleted_at IS NULL) AND NOT EXISTS (SELECT 1 FROM main.copie k JOIN main.libri l ON l.id = k.libro_id WHERE k.posizione_id = ?1 AND l.deleted_at IS NULL) AND NOT EXISTS (SELECT 1 FROM main.posizioni WHERE parent_id = ?1)", &[Sql::Integer(p)])
}
/// A move that is over keeps only the boxes nobody has emptied yet: the places of the others go, and its own after them.
fn sweep(c: &Connection, t: i64) -> Res<()> {
    let boxes: Vec<i64> = c.prepare("SELECT posizione_id FROM main.traslochi_scatole WHERE trasloco_id = ? AND posizione_id IS NOT NULL")?.query_map([t], |r| r.get(0))?.collect::<Result<_, _>>()?;
    for p in boxes { if bare(c, p)? { places::delete(c, p)?; } }
    if let Some(p) = c.query_row("SELECT posizione_id FROM main.traslochi WHERE id = ?", [t], |r| r.get::<_, Option<i64>>(0))? { if bare(c, p)? { places::delete(c, p)?; } }
    Ok(())
}

// ---- what is in the boxes ----------------------------------------------------------

/// What stands in a box is what is in it, whoever put it there or took it out, and from whichever page: the rows follow.
pub(crate) fn settle(c: &Connection) -> Res<()> {
    // nothing travels and nothing waits in a box: the pages of the shelves come here at every code they read
    if !is(c, "SELECT EXISTS (SELECT 1 FROM main.traslochi_scatole WHERE posizione_id IS NOT NULL) OR EXISTS (SELECT 1 FROM main.traslochi_voci WHERE tolta IS NULL) OR EXISTS (SELECT 1 FROM main.traslochi WHERE finito IS NOT NULL AND posizione_id IS NOT NULL)", &[])? { return Ok(()); }
    let now = crate::home::now();
    // in a box nothing has a number of its own: things come out in the order they went in
    c.execute("UPDATE main.libri SET posizione_progressiva = NULL WHERE posizione_progressiva IS NOT NULL AND posizione_id IN (SELECT posizione_id FROM main.traslochi_scatole WHERE posizione_id IS NOT NULL)", [])?;
    let out = "FROM main.traslochi_voci v JOIN main.traslochi_scatole s ON s.id = v.scatola_id JOIN main.traslochi t ON t.id = s.trasloco_id LEFT JOIN main.copie k ON k.id = v.copia_id LEFT JOIN main.libri l ON l.id = v.libro_id \
        WHERE v.tolta IS NULL AND (s.posizione_id IS NULL OR coalesce(k.posizione_id, l.posizione_id) IS NOT s.posizione_id)";
    // taken out while the boxes were being filled: as if it had never gone in. After they arrived: unpacked
    c.execute(&format!("DELETE FROM main.traslochi_voci WHERE id IN (SELECT v.id {out} AND s.arrivata IS NULL AND t.finito IS NULL)"), [])?;
    c.execute(&format!("UPDATE main.traslochi_voci SET tolta = ? WHERE id IN (SELECT v.id {out})"), [&now])?;
    // put in from another page: the copy keeps the place it came from, when a row of this move still says it.
    // From each box to what stands in it, in this order: the other way round is a look at the whole library for every box.
    let stands = |what: &str| format!("SELECT s.id AS scatola, s.trasloco_id, k.id, k.libro_id FROM main.traslochi_scatole s CROSS JOIN main.traslochi t ON t.id = s.trasloco_id AND t.finito IS NULL CROSS JOIN {what}");
    c.execute(&format!("INSERT INTO main.traslochi_voci (scatola_id, libro_id, copia_id, da_posizione_id, da_progressiva, da_percorso) SELECT i.scatola, i.libro_id, i.id, o.da_posizione_id, o.da_progressiva, o.da_percorso FROM ({} UNION ALL {}) i \
        LEFT JOIN main.traslochi_voci o ON o.id = (SELECT max(x.id) FROM main.traslochi_voci x JOIN main.traslochi_scatole y ON y.id = x.scatola_id WHERE x.copia_id = i.id AND y.trasloco_id = i.trasloco_id) \
        WHERE NOT EXISTS (SELECT 1 FROM main.traslochi_voci v WHERE v.scatola_id = i.scatola AND v.copia_id = i.id AND v.tolta IS NULL)",
        stands("main.libri l ON l.posizione_id = s.posizione_id CROSS JOIN main.copie k ON k.libro_id = l.id AND k.posizione_id IS NULL"), stands("main.copie k ON k.posizione_id = s.posizione_id")), [])?;
    // a box that arrived and has nothing left in it is empty; one that something went back into is not
    let left = LEFT.replace("traslochi_voci", "main.traslochi_voci").replace("JOIN libri", "JOIN main.libri");
    c.execute(&format!("UPDATE main.traslochi_scatole AS s SET svuotata = ? WHERE svuotata IS NULL AND arrivata IS NOT NULL AND EXISTS (SELECT 1 FROM main.traslochi_voci v WHERE v.scatola_id = s.id) AND {left} = 0"), [&now])?;
    c.execute(&format!("UPDATE main.traslochi_scatole AS s SET svuotata = NULL WHERE svuotata IS NOT NULL AND {left} > 0"), [])?;
    let over: Vec<i64> = c.prepare("SELECT DISTINCT t.id FROM main.traslochi t LEFT JOIN main.traslochi_scatole s ON s.trasloco_id = t.id WHERE t.finito IS NOT NULL AND (t.posizione_id IS NOT NULL OR s.posizione_id IS NOT NULL)")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    over.into_iter().try_for_each(|t| sweep(c, t))
}

/// A code read on the page of the shelves: what goes into a box that way is remembered with the place it left.
pub(crate) fn moved(c: &Connection, v: &mut Value) -> Res<()> {
    if !is(c, "SELECT EXISTS (SELECT 1 FROM main.traslochi_scatole WHERE posizione_id IS NOT NULL)", &[])? { return Ok(()); }
    let (m, to) = (&v["mossa"], v["mossa"]["a"]["posizione_id"].as_i64());
    let s = c.query_row("SELECT s.id, s.trasloco_id FROM main.traslochi_scatole s JOIN main.traslochi t ON t.id = s.trasloco_id WHERE t.finito IS NULL AND s.posizione_id = ?", [to], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    if let (Some((s, t)), Some(copy)) = (s, m["copia_id"].as_i64()) { write(c, s, t, m["libro_id"].as_i64().unwrap_or(0), copy, &m["da"])?; }
    settle(c)?;
    // the way back has to say where the thing stands now, and in a box that is without a number
    if is(c, "SELECT EXISTS (SELECT 1 FROM main.traslochi_scatole WHERE posizione_id = ?)", &[to.map_or(Sql::Null, Sql::Integer)])? { v["mossa"]["a"]["progressiva"] = Value::Null; }
    Ok(())
}

/// The row of a copy that has just been put in a box. From another box of the same move, it still came from the shelf it left.
fn write(c: &Connection, s: i64, t: i64, book: i64, copy: i64, from: &Value) -> Res<i64> {
    let was: Option<i64> = c.query_row("SELECT v.id FROM main.traslochi_voci v JOIN main.traslochi_scatole o ON o.id = v.scatola_id WHERE v.copia_id = ? AND v.tolta IS NULL AND o.trasloco_id = ?", [copy, t], |r| r.get(0)).optional()?;
    if let Some(v) = was { c.execute("UPDATE main.traslochi_voci SET scatola_id = ? WHERE id = ?", [s, v])?; return Ok(v); }
    let way = from["percorso"].as_str().unwrap_or("");
    // a copy with no place of its own stood with the first one: that is the place it goes back to
    let at = match from["posizione_id"].as_i64() { None if !way.is_empty() => c.query_row("SELECT posizione_id FROM main.libri WHERE id = ?", [book], |r| r.get(0))?, p => p };
    c.execute("INSERT INTO main.traslochi_voci (scatola_id, libro_id, copia_id, da_posizione_id, da_progressiva, da_percorso) VALUES (?, ?, ?, ?, ?, ?)", params![s, book, copy, at, from["progressiva"].as_i64(), way])?;
    Ok(c.last_insert_rowid())
}

struct Box { id: i64, of: i64, closed: bool, over: bool }
fn the_box(c: &Connection, id: i64) -> Res<Box> {
    c.query_row("SELECT s.id, s.trasloco_id, s.chiusa IS NOT NULL, t.finito IS NOT NULL FROM main.traslochi_scatole s JOIN main.traslochi t ON t.id = s.trasloco_id WHERE s.id = ?", [id], |r| Ok(Box { id: r.get(0)?, of: r.get(1)?, closed: r.get(2)?, over: r.get(3)? })).optional()?.ok_or_else(gone)
}
fn shut() -> Error { Error::new(409, "Questo trasloco è chiuso.") }
fn busy() -> Error { Error::new(409, "C’è già un trasloco in corso: chiudilo prima di cominciarne un altro.") }
/// A move that is still going on.
fn going(c: &Connection, t: i64) -> Res<()> {
    match c.query_row("SELECT finito IS NOT NULL FROM main.traslochi WHERE id = ?", [t], |r| r.get::<_, bool>(0)).optional()? { None => Err(gone()), Some(true) => Err(shut()), Some(false) => Ok(()) }
}

/// Puts a copy in a box. Gives its row, and whether it was not there already.
fn enter(c: &Connection, s: &Box, book: i64, copy: i64) -> Res<(i64, bool)> {
    let place = place_of(c, s.id)?;
    if let Some(v) = c.query_row("SELECT id FROM main.traslochi_voci WHERE scatola_id = ? AND copia_id = ? AND tolta IS NULL", [s.id, copy], |r| r.get(0)).optional()? { return Ok((v, false)); }
    let m = desk::shelve(c, &json!({ "copia_id": copy, "posizione_id": place }))?;
    // in a box nothing has a number of its own
    c.execute("UPDATE main.libri SET posizione_progressiva = NULL WHERE id = ? AND posizione_id = ?", [book, place])?;
    Ok((write(c, s.id, s.of, book, copy, &m["mossa"]["da"])?, true))
}

/// One code read while filling a box: another box of the move is where the next ones go, an item goes in this one.
fn pack(c: &Connection, id: i64, b: &Value) -> Res<Value> {
    let s = the_box(c, id)?;
    if s.over { return Err(shut()); }
    let found = match b["copia_id"].as_i64() {
        Some(k) => { let code: Option<String> = c.query_row("SELECT printf('LIB-%d-%d', libro_id, numero) FROM copie WHERE id = ?", [k], |r| r.get(0)).optional()?; desk::find(c, &code.ok_or_else(|| Error::new(404, "Copia non trovata."))?)? }
        None => desk::find(c, b["codice"].as_str().unwrap_or(""))?,
    };
    let k = match found {
        Some(Found::Place(p)) => return match c.query_row("SELECT id FROM main.traslochi_scatole WHERE posizione_id = ? AND trasloco_id = ?", [p, s.of], |r| r.get(0)).optional()? {
            Some(o) => Ok(json!({ "tipo": "scatola", "scatola": one_box(c, o)? })),
            None => Err(Error::new(422, "Questa è l’etichetta di un posto: leggi una scatola di questo trasloco, o un titolo da metterci.")),
        },
        Some(Found::Person(_)) => return Err(Error::new(422, "Questa è la tessera di una persona: leggi una scatola o un titolo.")),
        Some(Found::Copies(k)) => k,
        None => return Ok(json!({ "tipo": "ignoto", "codice": text::trim(b["codice"].as_str().unwrap_or("")) })),
    };
    let [x] = &k[..] else { return Ok(json!({ "tipo": "scegli", "copie": k })) };
    if s.closed { return Err(Error::new(409, "La scatola è chiusa: riaprila per metterci altro.")); }
    // what somebody else has at home does not travel in a box
    if !x["prestito"].is_null() { return Ok(json!({ "tipo": "prestito", "titolo": x["titolo"], "persona": x["persona"] })); }
    let (v, new) = enter(c, &s, x["libro_id"].as_i64().unwrap_or(0), x["copia_id"].as_i64().unwrap_or(0))?;
    Ok(json!({ "tipo": if new { "messo" } else { "gia" }, "voce": rows(c, &format!("{} WHERE v.id = ?", a_row()), &[Sql::Integer(v)])?.pop(), "scatola": box_only(c, s.id)? }))
}

/// Puts things back where they were, the last one first. What came from a place that is no longer there stays in its box.
fn back(c: &Connection, b: &Value) -> Res<Value> {
    let (mut done, mut kept) = (0, vec![]);
    for v in list(b, "voci").into_iter().rev() {
        let Some(x) = rows(c, &format!("SELECT v.libro_id, v.copia_id, v.da_posizione_id, v.da_progressiva, v.da_percorso, s.posizione_id AS qui, s.chiusa, s.arrivata, t.finito, l.titolo, l.posizione_progressiva AS n, \
            {FIRST} AS prima FROM main.traslochi_voci v JOIN main.traslochi_scatole s ON s.id = v.scatola_id JOIN main.traslochi t ON t.id = s.trasloco_id \
            JOIN main.libri l ON l.id = v.libro_id JOIN main.copie k ON k.id = v.copia_id WHERE v.id = ? AND v.tolta IS NULL"), &[Sql::Integer(v)])?.pop() else { continue };
        // a closed box on its way is as it was closed
        if !x["chiusa"].is_null() && x["arrivata"].is_null() && x["finito"].is_null() { return Err(Error::new(409, "La scatola è chiusa: riaprila per togliere qualcosa.")); }
        // the place it came from is no longer there, or nobody knows which it was
        if x["da_posizione_id"].is_null() && x["da_percorso"] != "" { kept.push(x["titolo"].clone()); continue; }
        let first = x["prima"] == 1;
        // the copies that stood with the first one, and were left where it was, stand with it again
        let stayed: Vec<i64> = if first { c.prepare("SELECT id FROM main.copie WHERE libro_id = ? AND id <> ? AND posizione_id = ?")?.query_map(params![x["libro_id"].as_i64(), x["copia_id"].as_i64(), x["da_posizione_id"].as_i64()], |r| r.get(0))?.collect::<Result<_, _>>()? } else { vec![] };
        let r = desk::back(c, &[json!({ "copia_id": x["copia_id"], "libro_id": x["libro_id"], "titolo": x["titolo"], "prima": first, "rimaste": stayed,
            "da": { "posizione_id": x["da_posizione_id"], "progressiva": x["da_progressiva"] }, "a": { "posizione_id": x["qui"], "progressiva": if first { x["n"].clone() } else { Value::Null } } })])?;
        if r["rimessi"] == 1 { done += 1 } else { kept.push(x["titolo"].clone()) }
        // a copy that is back beside the first one stands with it, as before
        if !first { c.execute("UPDATE main.copie SET posizione_id = NULL WHERE id = ?1 AND posizione_id IS (SELECT l.posizione_id FROM main.libri l WHERE l.id = ?2)", params![x["copia_id"].as_i64(), x["libro_id"].as_i64()])?; }
    }
    settle(c)?;
    // the boxes made for them, and left with nothing, go too
    for s in list(b, "scatole") { let _ = drop_box(c, s); }
    Ok(json!({ "rimessi": done, "lasciati": kept }))
}

/// What stands in a place and in those inside it, in the order of the shelves, with how much room each thing takes;
/// and what is out on loan, which stays out of the boxes.
fn plan(c: &Connection, place: i64) -> Res<(Value, Vec<Volume>)> {
    let p = entity_get(c, "shelves", place)?;
    let (mut order, mut left) = (vec![], vec![place]);
    while let Some(i) = left.pop() {
        // a box of a move is packed already
        if is(c, "SELECT EXISTS (SELECT 1 FROM main.traslochi_scatole WHERE posizione_id = ?)", &[Sql::Integer(i)])? { continue; }
        order.push(i);
        left.extend(c.prepare_cached("SELECT id FROM main.posizioni WHERE parent_id = ? ORDER BY ordine DESC, id DESC")?.query_map([i], |r| r.get::<_, i64>(0))?.collect::<Result<Vec<_>, _>>()?);
    }
    let (mut items, mut out, mut cm) = (vec![], vec![], 0.0);
    for i in order {
        // from what stands in the place to its loan, each found by its own index: a shelf does not cost a look at every copy and every loan
        for k in rows(c, &format!("SELECT k.id, l.id AS libro_id, l.titolo, l.dimensioni, l.numero_pagine, l.formato, l.tipo_media, x.id AS prestito, coalesce(pe.nome, x.persona) AS persona FROM {INSIDE} i CROSS JOIN copie k ON k.id = i.id CROSS JOIN libri l ON l.id = k.libro_id AND l.deleted_at IS NULL AND l.is_desiderata = 0 \
            LEFT JOIN prestiti x ON x.id = coalesce((SELECT y.id FROM prestiti y WHERE y.copia_id = k.id AND y.data_restituzione IS NULL), (SELECT min(y.id) FROM prestiti y WHERE y.libro_id = l.id AND y.copia_id IS NULL AND y.data_restituzione IS NULL AND l.copie_totali = 1)) \
            LEFT JOIN persone pe ON pe.id = x.persona_id WHERE k.stato <> 'persa' ORDER BY k.posizione_id IS NOT NULL, l.posizione_progressiva, l.id, k.numero"), &[Sql::Integer(i)])? {
            if !k["prestito"].is_null() { out.push(json!({ "libro_id": k["libro_id"], "titolo": k["titolo"], "persona": k["persona"] })); continue; }
            // as thick as the page of its shelf counts it: its measures, else its pages and binding, else its kind
            let t = crate::places::thick(&k).cm;
            cm += t;
            items.push((k["libro_id"].as_i64().unwrap_or(0), k["id"].as_i64().unwrap_or(0), t));
        }
    }
    let wide = c.query_row("SELECT larghezza_scatola FROM main.traslochi ORDER BY finito IS NOT NULL, id DESC LIMIT 1", [], |r| r.get::<_, f64>(0)).optional()?.unwrap_or(35.0);
    Ok((json!({ "posto": { "id": place, "percorso": p["percorso"] }, "titoli": items.len(), "centimetri": cm.round() as i64, "larghezza_scatola": wide as i64, "scatole": fill(&items, wide).len(), "in_prestito": out }), items))
}
/// The boxes a row of things fills, in its order: a new one when the next thing does not fit.
fn fill(items: &[Volume], wide: f64) -> Vec<Vec<(i64, i64)>> {
    let (mut all, mut used): (Vec<Vec<(i64, i64)>>, f64) = (vec![], 0.0);
    for (book, copy, t) in items {
        if all.is_empty() || used + t > wide { all.push(vec![]); used = 0.0; }
        used += t;
        all.last_mut().unwrap().push((*book, *copy));
    }
    all
}
/// A whole shelf into as many new boxes as it takes.
fn shelf(c: &Connection, t: i64, b: &Value) -> Res<Value> {
    going(c, t)?;
    let (v, items) = plan(c, b["posto"].as_i64().ok_or_else(gone)?)?;
    if items.is_empty() { return Err(Error::new(422, "Qui non c’è niente da mettere in scatola.")); }
    let wide: f64 = c.query_row("SELECT larghezza_scatola FROM main.traslochi WHERE id = ?", [t], |r| r.get(0))?;
    let (mut made, mut put) = (vec![], vec![]);
    for inside in fill(&items, wide) {
        let s = the_box(c, new_box(c, t, b)?)?;
        for (book, copy) in inside { put.push(enter(c, &s, book, copy)?.0); }
        made.push(s.id);
    }
    Ok(json!({ "scatole": made, "voci": put, "in_prestito": v["in_prestito"] }))
}

// ---- moves and boxes ------------------------------------------------------------------

fn width(b: &Value) -> Res<Option<i64>> {
    let Some(v) = b.get("larghezza_scatola").filter(|v| !v.is_null() && *v != "") else { return Ok(None) };
    v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).filter(|n| (5..=300).contains(n)).map(Some).ok_or_else(|| bad("Scegli una larghezza tra 5 e 300 centimetri.", "larghezza_scatola"))
}
fn note(b: &Value) -> Option<String> { Some(text::trim(b["nota"].as_str().unwrap_or("")).to_string()).filter(|s| !s.is_empty()) }

fn begin(c: &Connection, b: &Value) -> Res<Value> {
    if is(c, "SELECT EXISTS (SELECT 1 FROM main.traslochi WHERE finito IS NULL)", &[])? { return Err(busy()); }
    let name = text::collapse(b["nome"].as_str().unwrap_or(""));
    if name.is_empty() { return Err(bad("Il nome è obbligatorio.", "nome")); }
    // the boxes are as wide as those of the last time
    let wide = match width(b)? { Some(w) => w, None => c.query_row("SELECT larghezza_scatola FROM main.traslochi ORDER BY id DESC LIMIT 1", [], |r| r.get(0)).optional()?.unwrap_or(35) };
    c.execute("INSERT INTO main.traslochi (nome, iniziato, nota, larghezza_scatola) VALUES (?, ?, ?, ?)", params![name, catalog::today(), note(b), wide])?;
    let t = c.last_insert_rowid();
    room(c, t)?;
    one(c, t)
}
fn change(c: &Connection, t: i64, b: &Value) -> Res<Value> {
    let old: String = c.query_row("SELECT nome FROM main.traslochi WHERE id = ?", [t], |r| r.get(0)).optional()?.ok_or_else(gone)?;
    if let Some(n) = b.get("nome") {
        let name = text::collapse(n.as_str().unwrap_or(""));
        if name.is_empty() { return Err(bad("Il nome è obbligatorio.", "nome")); }
        if name != old {
            c.execute("UPDATE main.traslochi SET nome = ? WHERE id = ?", params![name, t])?;
            // its place is called after it
            if let Some(p) = c.query_row("SELECT posizione_id FROM main.traslochi WHERE id = ?", [t], |r| r.get::<_, Option<i64>>(0))? {
                let said = free(c, None, "stanza", &Words::of(c)?.say("Trasloco «{t}»").replace("{t}", &name))?;
                places::save(c, Some(p), &json!({ "nome": said }))?;
            }
        }
    }
    if b.get("nota").is_some() { c.execute("UPDATE main.traslochi SET nota = ? WHERE id = ?", params![note(b), t])?; }
    if let Some(w) = width(b)? { c.execute("UPDATE main.traslochi SET larghezza_scatola = ? WHERE id = ?", params![w, t])?; }
    tell(c)?;
    one(c, t)
}
/// A move begun by mistake goes away as long as nothing was put in a box.
fn remove(c: &Connection, t: i64) -> Res<Value> {
    if !is(c, "SELECT EXISTS (SELECT 1 FROM main.traslochi WHERE id = ?)", &[Sql::Integer(t)])? { return Err(gone()); }
    if is(c, "SELECT EXISTS (SELECT 1 FROM main.traslochi_voci v JOIN main.traslochi_scatole s ON s.id = v.scatola_id WHERE s.trasloco_id = ?)", &[Sql::Integer(t)])? { return Err(Error::new(409, "In questo trasloco qualcosa è già stato messo in scatola: chiudilo, e resta nello storico.")); }
    sweep(c, t)?;
    c.execute("DELETE FROM main.traslochi WHERE id = ?", [t])?;
    Ok(json!({ "ok": true }))
}
fn close(c: &Connection, t: i64) -> Res<Value> {
    going(c, t)?;
    c.execute("UPDATE main.traslochi SET finito = ? WHERE id = ?", params![catalog::today(), t])?;
    sweep(c, t)?;
    one(c, t)
}

/// Where a box goes: in words, or a place of the new house, or both.
fn whither(c: &Connection, b: &Value) -> Res<(Option<String>, Option<i64>)> {
    let to = b["destinazione_id"].as_i64().or_else(|| b["destinazione_id"].as_str().and_then(|s| s.trim().parse().ok()));
    if let Some(p) = to { if !is(c, "SELECT EXISTS (SELECT 1 FROM main.posizioni WHERE id = ?1) AND NOT EXISTS (SELECT 1 FROM main.traslochi_scatole WHERE posizione_id = ?1)", &[Sql::Integer(p)])? { return Err(bad("Elemento non trovato.", "destinazione_id")); } }
    Ok((Some(text::collapse(b["destinazione"].as_str().unwrap_or(""))).filter(|s| !s.is_empty()), to))
}
/// The next box. With no word about where it goes, it goes where the one before it goes.
fn new_box(c: &Connection, t: i64, b: &Value) -> Res<i64> {
    going(c, t)?;
    let n: i64 = c.query_row("SELECT coalesce(max(numero), 0) + 1 FROM main.traslochi_scatole WHERE trasloco_id = ?", [t], |r| r.get(0))?;
    let said = b.get("destinazione").is_some() || b.get("destinazione_id").is_some();
    let (words, place) = if said { whither(c, b)? } else { c.query_row("SELECT destinazione, destinazione_id FROM main.traslochi_scatole WHERE trasloco_id = ? ORDER BY numero DESC LIMIT 1", [t], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.unwrap_or_default() };
    c.execute("INSERT INTO main.traslochi_scatole (trasloco_id, numero, destinazione, destinazione_id) VALUES (?, ?, ?, ?)", params![t, n, words, place])?;
    let s = c.last_insert_rowid();
    place_of(c, s)?;
    Ok(s)
}
fn change_box(c: &Connection, id: i64, b: &Value) -> Res<Value> {
    let s = the_box(c, id)?;
    if s.over { return Err(shut()); }
    let now = crate::home::now();
    if b.get("destinazione").is_some() || b.get("destinazione_id").is_some() {
        let (words, place) = whither(c, b)?;
        if b.get("destinazione").is_some() { c.execute("UPDATE main.traslochi_scatole SET destinazione = ? WHERE id = ?", params![words, id])?; }
        if b.get("destinazione_id").is_some() { c.execute("UPDATE main.traslochi_scatole SET destinazione_id = ? WHERE id = ?", params![place, id])?; }
    }
    let on = |k: &str| b.get(k).map(|v| v == true || v == 1);
    match on("chiusa") { Some(true) => { c.execute("UPDATE main.traslochi_scatole SET chiusa = coalesce(chiusa, ?) WHERE id = ?", params![now, id])?; } Some(false) => { c.execute("UPDATE main.traslochi_scatole SET chiusa = NULL WHERE id = ?", [id])?; } None => {} }
    match on("arrivata") {
        // a box that arrives is a closed one
        Some(true) => { c.execute("UPDATE main.traslochi_scatole SET arrivata = coalesce(arrivata, ?1), chiusa = coalesce(chiusa, ?1) WHERE id = ?2", params![now, id])?; }
        Some(false) => {
            if is(c, "SELECT EXISTS (SELECT 1 FROM main.traslochi_voci WHERE scatola_id = ? AND tolta IS NOT NULL)", &[Sql::Integer(id)])? { return Err(Error::new(409, "Da questa scatola è già stato tolto qualcosa.")); }
            c.execute("UPDATE main.traslochi_scatole SET arrivata = NULL, svuotata = NULL WHERE id = ?", [id])?;
        }
        None => {}
    }
    tell(c)?;
    settle(c)?;
    one_box(c, id)
}
/// A box nothing ever went into, or that everything was taken out of before it left.
fn drop_box(c: &Connection, id: i64) -> Res<Value> {
    let s = the_box(c, id)?;
    if s.over { return Err(shut()); }
    if is(c, "SELECT EXISTS (SELECT 1 FROM main.traslochi_voci WHERE scatola_id = ?)", &[Sql::Integer(id)])? { return Err(Error::new(409, "La scatola non è vuota: rimetti prima a posto quello che contiene.")); }
    if let Some(p) = c.query_row("SELECT posizione_id FROM main.traslochi_scatole WHERE id = ?", [id], |r| r.get::<_, Option<i64>>(0))? { if !bare(c, p)? { return Err(Error::new(409, "La scatola non è vuota: rimetti prima a posto quello che contiene.")); } places::delete(c, p)?; }
    c.execute("DELETE FROM main.traslochi_scatole WHERE id = ?", [id])?;
    Ok(json!({ "ok": true }))
}
/// The day the boxes arrive: the code on the label of one, or its number.
fn arrive(c: &Connection, t: i64, b: &Value) -> Res<Value> {
    going(c, t)?;
    let typed = desk::bare(b["codice"].as_str().unwrap_or(""));
    let s: Option<i64> = match typed.parse::<i64>().ok().filter(|_| typed.len() < 6) {
        Some(n) => c.query_row("SELECT id FROM main.traslochi_scatole WHERE trasloco_id = ? AND numero = ?", [t, n], |r| r.get(0)).optional()?,
        None => match desk::find(c, typed)? { Some(Found::Place(p)) => c.query_row("SELECT id FROM main.traslochi_scatole WHERE trasloco_id = ? AND posizione_id = ?", [t, p], |r| r.get(0)).optional()?, _ => None },
    };
    let Some(s) = s else { return Ok(json!({ "tipo": "ignoto", "codice": typed })) };
    let n = c.execute("UPDATE main.traslochi_scatole SET arrivata = ?1, chiusa = coalesce(chiusa, ?1) WHERE id = ?2 AND arrivata IS NULL", params![crate::home::now(), s])?;
    settle(c)?;
    Ok(json!({ "tipo": if n == 1 { "arrivata" } else { "gia" }, "scatola": box_only(c, s)? }))
}

// ---- what the pages are told -----------------------------------------------------------

fn coded(mut b: Value) -> Value { b["codice"] = json!(b["posizione_id"].as_i64().map(desk::place_code)); b }
fn boxes(c: &Connection, t: i64) -> Res<Vec<Value>> { Ok(rows(c, &format!("{} WHERE s.trasloco_id = ? ORDER BY s.numero", a_box()), &[Sql::Integer(t)])?.into_iter().map(coded).collect()) }
fn box_only(c: &Connection, id: i64) -> Res<Value> { rows(c, &format!("{} WHERE s.id = ?", a_box()), &[Sql::Integer(id)])?.pop().map(coded).ok_or_else(gone) }
fn inside(c: &Connection, id: i64) -> Res<Vec<Value>> { rows(c, &format!("{} WHERE v.scatola_id = ? ORDER BY v.id", a_row()), &[Sql::Integer(id)]) }
/// A box with what went into it, what was taken out too.
fn one_box(c: &Connection, id: i64) -> Res<Value> {
    let mut b = box_only(c, id)?;
    let t = b["trasloco_id"].as_i64().unwrap_or(0);
    b["trasloco"] = rows(c, "SELECT id, nome, finito FROM main.traslochi WHERE id = ?", &[Sql::Integer(t)])?.pop().unwrap_or_default();
    // its own places are not where a box can be going
    b["trasloco"]["posizioni"] = json!(c.prepare("SELECT posizione_id FROM main.traslochi WHERE id = ?1 AND posizione_id IS NOT NULL UNION SELECT posizione_id FROM main.traslochi_scatole WHERE trasloco_id = ?1 AND posizione_id IS NOT NULL")?.query_map([t], |r| r.get::<_, i64>(0))?.collect::<Result<Vec<_>, _>>()?);
    b["voci"] = json!(inside(c, id)?);
    Ok(b)
}
/// A move with its boxes and its sums. One that is over says what is still in a box.
fn one(c: &Connection, t: i64) -> Res<Value> {
    let mut m = rows(c, "SELECT id, nome, iniziato, finito, nota, larghezza_scatola, posizione_id FROM main.traslochi WHERE id = ?", &[Sql::Integer(t)])?.pop().ok_or_else(gone)?;
    let b = boxes(c, t)?;
    for k in ["dentro", "messi"] { m[k] = json!(b.iter().filter_map(|x| x[k].as_i64()).sum::<i64>()); }
    for k in ["chiusa", "arrivata", "svuotata"] { m[k] = json!(b.iter().filter(|x| !x[k].is_null()).count()); }
    if !m["finito"].is_null() { m["rimasti"] = json!(rows(c, &format!("{} JOIN main.traslochi_scatole s ON s.id = v.scatola_id WHERE s.trasloco_id = ? AND v.tolta IS NULL ORDER BY s.numero, v.id", a_row().replace("l.titolo,", "l.titolo, s.numero AS scatola,")), &[Sql::Integer(t)])?); }
    m["scatole"] = json!(b);
    Ok(m)
}
/// The move that is going on, the ones that are over, and what is out on loan and so in no box.
fn all(c: &Connection) -> Res<Value> {
    let open: Option<i64> = c.query_row("SELECT id FROM main.traslochi WHERE finito IS NULL ORDER BY id LIMIT 1", [], |r| r.get(0)).optional()?;
    let past = rows(c, "SELECT t.id, t.nome, t.iniziato, t.finito, (SELECT count(*) FROM main.traslochi_scatole s WHERE s.trasloco_id = t.id) AS scatole, \
        (SELECT count(*) FROM traslochi_voci v JOIN libri l ON l.id = v.libro_id AND l.deleted_at IS NULL JOIN main.traslochi_scatole s ON s.id = v.scatola_id WHERE s.trasloco_id = t.id) AS messi FROM main.traslochi t WHERE t.id IS NOT ?1 ORDER BY t.finito IS NOT NULL, t.finito DESC, t.id DESC", &[open.map_or(Sql::Null, Sql::Integer)])?;
    let out = if open.is_some() { rows(c, "SELECT l.id AS libro_id, l.titolo, coalesce(pe.nome, x.persona) AS persona FROM prestiti x JOIN libri l ON l.id = x.libro_id AND l.deleted_at IS NULL LEFT JOIN persone pe ON pe.id = x.persona_id WHERE x.data_restituzione IS NULL ORDER BY l.ordine_titolo, x.id LIMIT 500", &[])? } else { vec![] };
    Ok(json!({ "aperto": open.map(|t| one(c, t)).transpose()?, "passati": past, "in_prestito": out }))
}

// ---- paper -----------------------------------------------------------------------------

/// What is printed on the label of each box: the name of the move, the number large, where it goes, how much is in it; and its code.
pub(crate) fn stickers(c: &Connection, t: i64, only: &[i64]) -> Res<Vec<Sticker>> {
    let w = Words::of(c)?;
    let m = one(c, t)?;
    Ok(m["scatole"].as_array().into_iter().flatten().filter(|b| only.is_empty() || b["id"].as_i64().is_some_and(|i| only.contains(&i))).filter_map(|b| {
        let code = b["codice"].as_str()?.to_string();
        Some((b["numero"].as_i64()?, vec![(m["nome"].as_str().unwrap_or("").to_string(), false, 0.7), (b["dove"].as_str().unwrap_or("").to_string(), true, 1.2), (w.say("Titoli: {n}").replace("{n}", &b["dentro"].to_string()), false, 0.6)], code))
    }).collect())
}

/// The sheets of a move: what each box holds, all the boxes with where they go, and what it all is worth.
fn paper(app: &App, t: i64, r: &Req) -> Res<Reply> {
    let c = app.db();
    let w = Words::of(&c)?;
    let m = one(&c, t)?;
    let s = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    let named = w.say("Trasloco «{t}»").replace("{t}", &s(&m, "nome"));
    let titled = |b: &Value| w.say("Scatola {n}").replace("{n}", &b["numero"].to_string());
    let count = |n: &Value| w.say("Titoli: {n}").replace("{n}", &n.to_string());
    let all: Vec<&Value> = m["scatole"].as_array().into_iter().flatten().filter(|b| r.q("scatola").is_empty() || b["id"].as_i64().is_some_and(|i| r.q("scatola").parse() == Ok(i))).collect();
    if all.is_empty() { return Err(Error::new(422, "Non c’è niente da stampare.")); }
    let today = w.day(&catalog::today());
    let (sheets, name): (Vec<Vec<Line>>, &str) = match r.q("cosa") {
        "contenuto" => (all.iter().map(|b| {
            let mut l: Vec<Line> = vec![(format!("{} · {named}", titled(b)), true, 18.0, 0.0)];
            if !s(b, "dove").is_empty() { l.push((w.say("Destinazione: {d}").replace("{d}", &s(b, "dove")), false, 11.0, 4.0)); }
            l.push((format!("{today} · {}", count(&b["dentro"])), false, 10.0, 2.0));
            for v in inside(&c, b["id"].as_i64().unwrap_or(0))?.iter().filter(|v| v["tolta"].is_null()) {
                l.push((if v["copie_totali"].as_i64().is_some_and(|n| n > 1) { format!("{} ({})", s(v, "titolo"), w.say("Copia {n}").replace("{n}", &v["numero"].to_string())) } else { s(v, "titolo") }, true, 10.0, 8.0));
                if !s(v, "autore").is_empty() { l.push((s(v, "autore"), false, 9.0, 0.0)); }
                if !s(v, "da_percorso").is_empty() { l.push((format!("{}: {}", w.say("Era in"), s(v, "da_percorso")), false, 8.0, 0.0)); }
            }
            Ok(l)
        }).collect::<Res<_>>()?, "scatole"),
        "riepilogo" => {
            let mut l: Vec<Line> = vec![(named.clone(), true, 18.0, 0.0), (format!("{today} · {} · {}", w.say("Scatole: {n}").replace("{n}", &all.len().to_string()), count(&m["dentro"])), false, 10.0, 2.0)];
            for b in &all {
                l.push((if s(b, "dove").is_empty() { titled(b) } else { format!("{} · {}", titled(b), s(b, "dove")) }, true, 11.0, 8.0));
                let state = [("svuotata", "Svuotata"), ("arrivata", "Arrivata"), ("chiusa", "Chiusa")].into_iter().find(|k| !b[k.0].is_null()).map(|k| w.say(k.1));
                l.push((std::iter::once(count(&b["dentro"])).chain(state).collect::<Vec<_>>().join(" · "), false, 9.0, 0.0));
            }
            (vec![l], "riepilogo")
        }
        "valori" => {
            let mut l: Vec<Line> = vec![(named.clone(), true, 18.0, 0.0), (format!("{} · {today} · {}", w.say("Valori per l’assicurazione"), count(&m["dentro"])), false, 10.0, 2.0)];
            let (mut paid, mut worth, mut sure, mut unknown) = (0.0, 0.0, 0.0, 0);
            for b in &all {
                // the value is written on the item: it is that of its first copy, as in the inventory
                let inside = rows(&c, &format!("SELECT l.titolo, {WHO} AS autore, coalesce(k.etichetta, printf('LIB-%06d-%d', l.id, k.numero)) AS codice, CASE WHEN {FIRST} THEN l.prezzo ELSE k.prezzo END AS prezzo, CASE WHEN {FIRST} THEN l.value END AS valore \
                    FROM traslochi_voci v JOIN libri l ON l.id = v.libro_id AND l.deleted_at IS NULL JOIN copie k ON k.id = v.copia_id WHERE v.scatola_id = ? AND v.tolta IS NULL ORDER BY v.id"), &[Sql::Integer(b["id"].as_i64().unwrap_or(0))])?;
                if inside.is_empty() { continue; }
                l.push((if s(b, "dove").is_empty() { titled(b) } else { format!("{} · {}", titled(b), s(b, "dove")) }, true, 11.0, 10.0));
                for v in &inside {
                    let (price, value) = (v["prezzo"].as_f64(), v["valore"].as_f64());
                    paid += price.unwrap_or(0.0); worth += value.unwrap_or(0.0); sure += value.or(price).unwrap_or(0.0); unknown += (price.is_none() && value.is_none()) as i32;
                    l.push((s(v, "titolo"), false, 9.5, 5.0));
                    let money = [(price, "Prezzo"), (value, "Valore")].into_iter().filter_map(|(n, k)| Some(format!("{}: {}", w.say(k), w.money(n?))));
                    l.push(([s(v, "autore"), s(v, "codice")].into_iter().filter(|x| !x.is_empty()).chain(money).collect::<Vec<_>>().join(" · "), false, 8.0, 0.0));
                }
            }
            l.push((format!("{}: {} · {}: {}", w.say("Prezzo"), w.money(paid), w.say("Valore"), w.money(worth)), true, 10.0, 14.0));
            l.push((format!("{}: {}", w.say("Valore complessivo, con il prezzo dove il valore manca"), w.money(sure)), true, 11.0, 2.0));
            if unknown > 0 { l.push((w.say("Senza prezzo né valore: {n}").replace("{n}", &unknown.to_string()), false, 9.0, 2.0)); }
            (vec![l], "valori")
        }
        _ => return Err(bad("Valore non valido.", "cosa")),
    };
    Ok(Reply::File { name: format!("trasloco-{name}-{}.pdf", catalog::today()), mime: "application/pdf".into(), bytes: labels::paper(&sheets)? })
}

pub(crate) fn route(app: &App, m: &str, p: &[&str], r: &Req) -> Res<Reply> {
    let id = |s: &str| s.parse::<i64>().map_err(|_| gone());
    // every answer begins from what stands in the boxes now
    let with = |f: &dyn Fn(&Connection) -> Res<Value>| -> Res<Reply> { Ok(Reply::Json(200, tx(app, |c| { settle(c)?; f(c) })?)) };
    match (m, p) {
        ("GET", []) => with(&all),
        ("POST", []) => { let b = r.json()?; with(&|c| begin(c, &b)) }
        ("GET", ["plan"]) => { let at = id(r.q("posto"))?; with(&|c| Ok(plan(c, at)?.0)) }
        ("POST", ["back"]) => { let b = r.json()?; with(&|c| back(c, &b)) }
        ("GET", ["boxes", s]) => { let s = id(s)?; with(&|c| one_box(c, s)) }
        ("PUT", ["boxes", s]) => { let (s, b) = (id(s)?, r.json()?); with(&|c| change_box(c, s, &b)) }
        ("DELETE", ["boxes", s]) => { let s = id(s)?; with(&|c| drop_box(c, s)) }
        ("POST", ["boxes", s, "pack"]) => { let (s, b) = (id(s)?, r.json()?); with(&|c| pack(c, s, &b)) }
        ("GET", [t]) => { let t = id(t)?; with(&|c| one(c, t)) }
        ("PUT", [t]) => { let (t, b) = (id(t)?, r.json()?); with(&|c| change(c, t, &b)) }
        ("DELETE", [t]) => { let t = id(t)?; with(&|c| remove(c, t)) }
        ("POST", [t, "boxes"]) => { let (t, b) = (id(t)?, r.json().unwrap_or_default()); with(&|c| one_box(c, new_box(c, t, &b)?)) }
        ("POST", [t, "shelf"]) => { let (t, b) = (id(t)?, r.json()?); with(&|c| shelf(c, t, &b)) }
        ("POST", [t, "arrive"]) => { let (t, b) = (id(t)?, r.json()?); with(&|c| arrive(c, t, &b)) }
        // the places of the empty boxes go: a copy first, as before whatever is not taken back with a click
        ("POST", [t, "close"]) => { let t = id(t)?; crate::copies::make(app, &app.db(), "trasloco")?; with(&|c| close(c, t)) }
        ("GET", [t, "paper"]) => paper(app, id(t)?, r),
        _ => Err(gone()),
    }
}
