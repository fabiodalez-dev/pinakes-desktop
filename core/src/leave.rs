//! What leaves the library for good: sold, given away, donated, lost. The item is put aside exactly as the bin does and
//! marked `uscito`, so that the bin never lists, restores or empties it; a row of `uscite` says why, when, to whom and
//! for how much. Of an item with several copies one may leave alone: the record stays, and the row keeps what was
//! written of that copy, to put it back as it was.
use crate::{catalog::{self, is_date, rows, today}, copies, digital, exemplars, figures, isbn, people, routes::{drop_covers, tx}, text, App, Error, Reply, Req, Res};
use rusqlite::{params, params_from_iter, types::Value as Sql, Connection, OptionalExtension};
use serde_json::{json, Value};

/// Why something leaves, in the order the pages say them.
pub const REASONS: [&str; 5] = ["venduto", "regalato", "donato", "perso", "altro"];
/// What is still told of: a copy that left an item now in the bin says nothing until the item is taken out of it.
pub const TOLD: &str = "(l.deleted_at IS NULL OR l.uscito = 1)";

fn bad(msg: &str, field: &str) -> Error { Error::new(422, msg).with(json!({ "field": field })) }
fn gone() -> Error { Error::new(404, "Elemento non trovato.") }
fn num(s: &str) -> Res<i64> { s.parse().map_err(|_| gone()) }
fn ok(v: Value) -> Res<Reply> { Ok(Reply::Json(200, v)) }

pub fn route(app: &App, m: &str, p: &[&str], r: &Req) -> Res<Reply> {
    match (m, p) {
        ("POST", ["books", id, "leave"]) => {
            let (id, b) = (num(id)?, r.json()?);
            let u = tx(app, |c| leave(c, id, &b))?;
            Ok(Reply::Json(201, row(&app.db(), u)?))
        }
        // «È tornato»
        ("DELETE", ["books", id, "leave"]) => {
            let (id, which) = (num(id)?, Some(r.q("uscita")).filter(|u| !u.is_empty()).map(num).transpose()?);
            tx(app, |c| back(c, id, which))?;
            ok(catalog::get(&app.db(), id)?)
        }
        ("GET", ["left"]) => ok(list(&app.db(), r)?),
        ("GET", ["left", "had"]) => ok(had(&app.db(), r)?),
        ("GET", ["left", id]) => ok(read(&app.db(), num(id)?)?),
        ("DELETE", ["left", id]) => ok(forever(app, num(id)?)?),
        ("GET", ["stats", "left"]) => ok(numbers(&app.db(), r)?),
        _ => Err(gone()),
    }
}

/// The copy that leaves when nobody says which: as `exemplars::fit` chooses, the last one and first those of which
/// nothing is written, never one that is out with somebody. Something lost is first the copy already marked so.
fn any_copy(c: &Connection, book: i64, lost: bool) -> Res<i64> {
    c.query_row("SELECT id FROM copie k WHERE libro_id = ?1 AND NOT EXISTS (SELECT 1 FROM prestiti x WHERE x.copia_id = k.id AND x.data_restituzione IS NULL) \
        ORDER BY ?2 AND k.stato = 'persa' DESC, k.numero = (SELECT min(numero) FROM copie WHERE libro_id = ?1), k.etichetta IS NOT NULL OR k.stato <> '' OR k.nota IS NOT NULL OR k.posizione_id IS NOT NULL OR k.condizione IS NOT NULL OR k.proprietario IS NOT NULL OR k.prezzo IS NOT NULL OR k.data_acquisizione IS NOT NULL, numero DESC LIMIT 1", params![book, lost], |r| r.get(0)).optional()?
        .ok_or_else(|| Error::new(409, "Tutte le copie sono in prestito: registra prima una restituzione."))
}

/// Something leaves: the whole item, or one copy of an item that has several. Gives the number of the row that says so.
pub fn leave(c: &Connection, id: i64, b: &Value) -> Res<i64> {
    let l = catalog::get(c, id)?;
    let s = |k: &str| match &b[k] { Value::String(s) => Some(text::trim(s).to_string()).filter(|s| !s.is_empty()), Value::Number(n) => Some(n.to_string()), _ => None };
    let why = s("motivo").filter(|m| REASONS.contains(&m.as_str())).ok_or_else(|| bad("Scegli perché esce dalla biblioteca.", "motivo"))?;
    let day = s("giorno").unwrap_or_else(today);
    if !is_date(&day) { return Err(bad("Data non valida.", "giorno")); }
    let got = s("prezzo").map(|p| catalog::price(&p)).transpose()?.flatten();
    if l["is_desiderata"] == 1 { return Err(Error::new(409, "Non è mai entrato in biblioteca: è ancora un desiderio.")); }
    // somebody known, or a name: the name becomes nobody new, and is the person when there is one called so
    let known = match b["persona_id"].as_i64() { Some(p) => Some(people::get(c, p)?), None => None };
    let whom = s("a_chi").map(|n| text::collapse(&n)).or_else(|| known.as_ref().and_then(|p| p["nome"].as_str().map(String::from)));
    let person: Option<i64> = match (&known, &whom) {
        (Some(p), _) => p["id"].as_i64(),
        (None, Some(n)) => c.query_row("SELECT id FROM persone WHERE chiave = ?", [people::key(n)], |r| r.get(0)).optional()?,
        _ => None,
    };
    let asked = b["copia_id"].as_i64().or_else(|| s("copia_id").and_then(|k| k.parse().ok()));
    let all = exemplars::list(c, id)?;
    if let Some(k) = asked { if !all.iter().any(|x| x["id"] == k) { return Err(Error::new(404, "Copia non trovata.")); } }
    let whole = all.len() < 2 || asked.is_none() && (b["tutte"] == 1 || b["tutte"] == true);
    let (copy, paid) = if whole {
        if catalog::open_loans(c, id)? > 0 { return Err(Error::new(409, "Il libro è in prestito: registra prima la restituzione.")); }
        c.execute("UPDATE main.libri SET deleted_at = datetime('now'), uscito = 1 WHERE id = ?", [id])?;
        (None, None)
    } else {
        let k = match asked { Some(k) => k, None => any_copy(c, id, why == "perso")? };
        let x = all.iter().find(|x| x["id"] == k).ok_or_else(gone)?;
        // what the item had cost and the day it came, as they are said while this copy is still of it
        let cost = |c: &Connection| -> Res<(f64, String)> { Ok(c.query_row(&format!("SELECT {}, {} FROM libri l WHERE l.id = ?", figures::PAID, figures::CAME), [id], |r| Ok((r.get(0)?, r.get(1)?)))?) };
        let (before, came) = cost(c)?;
        let mut kept = json!({ "entrato": came, "posizione_id": if x["prima"] == 1 { &x["posizione_id"] } else { &x["propria"] } });
        for f in ["numero", "etichetta", "stato", "nota", "condizione", "proprietario", "prezzo", "data_acquisizione"] { kept[f] = x[f].clone(); }
        exemplars::delete(c, k)?;
        let paid = ((before - cost(c)?.0) * 100.0).round() / 100.0;
        (Some(kept.to_string()), Some(paid).filter(|p| *p > 0.0))
    };
    c.execute("INSERT INTO main.uscite (libro_id, motivo, giorno, a_chi, persona_id, prezzo, nota, copia, pagato) VALUES (?,?,?,?,?,?,?,?,?)", params![id, why, day, whom, person, got, s("nota"), copy, paid])?;
    Ok(c.last_insert_rowid())
}

/// «È tornato»: the item is in the collection as it was, in its place if the place is still there; or the copy is of its
/// item again, with what was written of it. `which` names the row; without it, the one that says the whole item left.
pub fn back(c: &Connection, book: i64, which: Option<i64>) -> Res<()> {
    let (u, copy, out, binned): (i64, Option<String>, bool, bool) = c.query_row("SELECT u.id, u.copia, l.uscito, l.deleted_at IS NOT NULL FROM uscite u JOIN libri l ON l.id = u.libro_id \
        WHERE u.libro_id = ?1 AND CASE WHEN ?2 IS NULL THEN u.copia IS NULL AND l.uscito = 1 ELSE u.id = ?2 END", params![book, which], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).optional()?.ok_or_else(gone)?;
    match copy {
        None => {
            if !out { return Err(gone()); }
            c.execute("UPDATE main.libri SET uscito = 0 WHERE id = ?", [book])?;
            // its code may have been given to another record meanwhile: that one is named, and nothing changes
            catalog::restore(c, book).map_err(|e| if e.status == 409 && e.data["id"].is_i64() { Error::new(409, "Il suo codice è ora di un’altra scheda: non può tornare com’era.").with(e.data) } else { e })?;
        }
        Some(kept) => {
            if binned { return Err(Error::new(409, if out { "Anche la scheda è uscita dalla biblioteca: va fatta tornare prima quella." } else { "La scheda è nel cestino: va recuperata prima quella." })); }
            let mut k: Value = serde_json::from_str(&kept).unwrap_or(json!({}));
            let o = k.as_object_mut().ok_or_else(gone)?;
            for f in ["entrato", "numero"] { o.remove(f); }
            // a place that is no longer there, a code that is now of another copy: it comes back without
            let place = o.get("posizione_id").and_then(Value::as_i64);
            if place.is_none() || !c.query_row("SELECT EXISTS (SELECT 1 FROM posizioni WHERE id = ?)", [place], |r| r.get::<_, bool>(0))? { o.remove("posizione_id"); }
            let code = o.get("etichetta").and_then(Value::as_str).map(String::from);
            if code.is_none() || c.query_row("SELECT EXISTS (SELECT 1 FROM main.copie WHERE etichetta = ?)", [&code], |r| r.get::<_, bool>(0))? { o.remove("etichetta"); }
            o.retain(|_, v| !v.is_null() && *v != json!(""));
            exemplars::add(c, book, &k)?;
        }
    }
    c.execute("DELETE FROM main.uscite WHERE id = ?", [u])?;
    Ok(())
}

/// «Elimina per sempre», after a copy of the library as for the bin: the item with all that hangs from it, or only the
/// line that told of a copy.
pub fn forever(app: &App, u: i64) -> Res<Value> {
    let (book, whole): (i64, bool) = app.db().query_row("SELECT u.libro_id, u.copia IS NULL AND l.uscito = 1 FROM uscite u JOIN libri l ON l.id = u.libro_id WHERE u.id = ?", [u], |r| Ok((r.get(0)?, r.get(1)?)))?;
    copies::make(app, &app.db(), "eliminazione")?;
    let files = tx(app, |c| {
        if !whole { c.execute("DELETE FROM main.uscite WHERE id = ?", [u])?; return Ok(vec![]); }
        let mut f = rows(c, "SELECT copertina AS file FROM main.libri WHERE id = ?1 AND uscito = 1 UNION ALL SELECT file FROM foto WHERE libro_id = ?1 UNION ALL SELECT file FROM allegati WHERE libro_id = ?1", &[Sql::Integer(book)])?;
        c.execute("DELETE FROM main.libri WHERE id = ? AND uscito = 1", [book])?;
        Ok(f.iter_mut().map(|x| x["file"].take()).collect::<Vec<_>>())
    })?;
    if whole { digital::tidy(app, &app.db()); }
    drop_covers(app, &files.iter().collect::<Vec<_>>());
    Ok(json!({ "eliminati": 1 }))
}

const SHOWN: &str = "SELECT u.id, u.libro_id, u.motivo, u.giorno, u.a_chi, u.persona_id, p.nome AS persona, u.prezzo, u.nota, u.copia IS NULL AS intero, l.titolo, l.sottotitolo, l.tipo_media, l.copertina, l.anno_pubblicazione, \
    (SELECT json_group_array(json_object('id', id, 'nome', nome, 'pseudonimo', pseudonimo, 'ruolo', ruolo)) FROM (SELECT a.id, a.nome, a.pseudonimo, la.ruolo FROM libri_autori la JOIN autori a ON a.id = la.autore_id WHERE la.libro_id = l.id ORDER BY la.ordine, a.id)) AS autori \
    FROM uscite u JOIN libri l ON l.id = u.libro_id LEFT JOIN persone p ON p.id = u.persona_id";
fn dress(mut x: Value) -> Value {
    x["autori"] = x["autori"].as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or(json!([]));
    x
}
/// One row as the pages show it.
pub fn row(c: &Connection, u: i64) -> Res<Value> {
    rows(c, &format!("{SHOWN} WHERE u.id = ? AND {TOLD}"), &[Sql::Integer(u)])?.into_iter().next().map(dress).ok_or_else(gone)
}
/// What left, to read: the record as it was, and how it went.
pub fn read(c: &Connection, u: i64) -> Res<Value> {
    let out = row(c, u)?;
    let mut b = catalog::get_any(c, out["libro_id"].as_i64().unwrap_or(0))?;
    b["uscita"] = out;
    Ok(b)
}

/// What a request asks of what left: why, in which year or between which days, to whom, which kind of thing, which words.
fn asked(r: &Req) -> Res<(String, Vec<Sql>)> {
    let (mut w, mut p) = (vec![TOLD.to_string()], vec![]);
    let why = r.q("motivo");
    if !why.is_empty() {
        if !REASONS.contains(&why) { return Err(bad("Valore non valido.", "motivo")); }
        w.push("u.motivo = ?".into());
        p.push(Sql::Text(why.into()));
    }
    if !r.q("anno").is_empty() {
        let y: i64 = r.q("anno").parse().ok().filter(|y| (1000..=9999).contains(y)).ok_or_else(|| bad("Valore non valido.", "anno"))?;
        w.push("substr(u.giorno, 1, 4) = ?".into());
        p.push(Sql::Text(y.to_string()));
    }
    for (k, op) in [("dal", ">="), ("al", "<=")] {
        if r.q(k).is_empty() { continue; }
        if !is_date(r.q(k)) { return Err(bad("Data non valida.", k)); }
        w.push(format!("u.giorno {op} ?"));
        p.push(Sql::Text(r.q(k).into()));
    }
    if !r.q("persona").is_empty() {
        w.push("u.persona_id = ?".into());
        p.push(Sql::Integer(r.q("persona").parse().map_err(|_| bad("Valore non valido.", "persona"))?));
    }
    if !r.q("media").is_empty() {
        w.push("l.tipo_media = ?".into());
        p.push(Sql::Text(r.q("media").into()));
    }
    for t in r.q("q").split_whitespace().map(text::fold).filter(|t| !t.is_empty()) {
        let at = format!("?{}", p.len() + 1);
        w.push(format!("(instr(l.cerca_fold, {at}) > 0 OR instr(piega(coalesce(u.a_chi, '') || ' ' || coalesce(u.nota, '')), {at}) > 0)"));
        p.push(Sql::Text(t));
    }
    Ok((format!("WHERE {}", w.join(" AND ")), p))
}

/// The page of what left: the latest first, what the rows found add up to, and what there is to choose among.
pub fn list(c: &Connection, r: &Req) -> Res<Value> {
    let (w, p) = asked(r)?;
    let from = "FROM uscite u JOIN libri l ON l.id = u.libro_id";
    let (n, got, priced): (i64, f64, i64) = c.query_row(&format!("SELECT count(*), round(coalesce(sum(u.prezzo), 0), 2), count(u.prezzo) {from} {w}"), params_from_iter(&p), |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?)))?;
    let per: i64 = r.q("per").parse().unwrap_or(50).clamp(1, 200);
    let page: i64 = r.q("page").parse().unwrap_or(1).max(1);
    let items: Vec<Value> = rows(c, &format!("{SHOWN} {w} ORDER BY u.giorno DESC, u.id DESC LIMIT {per} OFFSET {}", (page - 1).saturating_mul(per)), &p)?.into_iter().map(dress).collect();
    // what there is to choose among does not shrink with what was chosen
    let years: Vec<i64> = c.prepare(&format!("SELECT DISTINCT CAST(substr(u.giorno, 1, 4) AS INTEGER) {from} WHERE {TOLD} ORDER BY 1 DESC"))?.query_map([], |x| x.get(0))?.collect::<Result<_, _>>()?;
    let people = rows(c, &format!("SELECT p.id, p.nome, count(*) AS n {from} JOIN persone p ON p.id = u.persona_id WHERE {TOLD} GROUP BY p.id ORDER BY in_ordine(p.nome)"), &[])?;
    let by: Vec<Value> = rows(c, &format!("SELECT u.motivo AS id, count(*) AS n {from} WHERE {TOLD} GROUP BY 1"), &[])?;
    let reasons: Vec<&Value> = REASONS.iter().filter_map(|m| by.iter().find(|x| x["id"] == *m)).collect();
    Ok(json!({ "items": items, "total": n, "page": page, "per": per, "totali": { "n": n, "ricavato": got, "con_prezzo": priced }, "anni": years, "persone": people, "motivi": reasons }))
}

/// What once left and has this code or this title: said, in one quiet line, to who is adding it again.
pub fn had(c: &Connection, r: &Req) -> Res<Value> {
    let (code, title) = (r.q("isbn"), text::fold(&text::collapse(r.q("titolo"))));
    let (ten, thirteen) = isbn::typed(code).map(|i| isbn::variants(&i)).unwrap_or_default();
    let thirteen = thirteen.or_else(|| isbn::normalize_ean(code));
    if ten.is_none() && thirteen.is_none() && title.is_empty() { return Ok(json!({ "items": [] })); }
    let text = |v: Option<String>| v.map(Sql::Text).unwrap_or(Sql::Null);
    let items = rows(c, "SELECT u.id, u.libro_id, l.titolo, u.motivo, u.giorno, 1 AS intero FROM uscite u JOIN libri l ON l.id = u.libro_id WHERE l.uscito = 1 AND u.copia IS NULL \
        AND (l.isbn10 = ?1 OR l.isbn13 = ?2 OR l.ean = ?2 OR ?3 <> '' AND piega(l.titolo) = ?3) ORDER BY u.giorno DESC, u.id DESC LIMIT 3", &[text(ten), text(thirteen), Sql::Text(title)])?;
    Ok(json!({ "items": items }))
}

/// The figures: what left year by year and why, and what came back in money. Each row goes with the question that finds
/// as many on the page of what left; a period and a kind of thing narrow both alike.
pub fn numbers(c: &Connection, r: &Req) -> Res<Value> {
    let only = Req { method: String::new(), path: String::new(), query: r.query.iter().filter(|(k, _)| ["dal", "al", "media"].contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect(), body: vec![] };
    let (w, p) = asked(&only)?;
    let from = "FROM uscite u JOIN libri l ON l.id = u.libro_id";
    let group = |what: &str, order: &str| rows(c, &format!("SELECT {what} AS nome, count(*) AS n, round(coalesce(sum(u.prezzo), 0), 2) AS ricavato {from} {w} GROUP BY 1 ORDER BY {order}"), &p);
    let mut years = group("substr(u.giorno, 1, 4)", "1")?;
    for x in &mut years { x["q"] = json!({ "anno": x["nome"].as_str().and_then(|y| y.parse::<i64>().ok()) }); }
    let mut why = group("u.motivo", "n DESC, 1")?;
    for x in &mut why { x["q"] = json!({ "motivo": x["nome"] }); }
    let (n, got, sold): (i64, f64, i64) = c.query_row(&format!("SELECT count(*), round(coalesce(sum(u.prezzo), 0), 2), coalesce(sum(u.motivo = 'venduto'), 0) {from} {w}"), params_from_iter(&p), |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?)))?;
    Ok(json!({ "totali": { "n": n, "ricavato": got, "venduti": sold }, "anni": years, "motivi": { "righe": why } }))
}
