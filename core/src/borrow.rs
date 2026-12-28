//! The page of who borrows: a link for one person, which shows what they have and when it is due, and takes what they ask.
//! It is a door of its own (see home.rs): nothing else of the library passes through here.
use crate::{catalog::{self, rows}, db, home, people, readers, text, App, Error, Reply, Req, Res};
use rusqlite::{params, types::Value as Sql, Connection, OptionalExtension};
use serde_json::{json, Value};

/// The links that are good: whose, the digest of the code, whether the titles can be searched.
const LINKS: &str = "prestiti_collegamenti";
/// Questions of one person nobody has answered yet: more than these are not taken.
const MOST: i64 = 20;

fn bad(m: &str, field: &str) -> Error { Error::new(422, m).with(json!({ "field": field })) }
fn gone() -> Error { Error::new(404, "Elemento non trovato.") }
fn links(c: &Connection) -> Res<Vec<Value>> { Ok(db::setting(c, LINKS)?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()) }
fn store(c: &Connection, l: &[Value]) -> Res<()> { db::set_setting(c, LINKS, &json!(l).to_string()) }
/// A number alone could be of somebody else, in a library put back from a copy.
fn is(l: &Value, p: &Value) -> bool { l["persona"] == p["id"] && l["nata"] == p["created_at"] }

pub struct Link { pub person: Value, pub searches: bool }

/// Whose the code is, if it is still good.
pub fn known(app: &App, code: &str) -> Option<Link> {
    if code.len() != 32 { return None; }
    let (c, d) = (app.db(), home::digest(code));
    let mut all = links(&c).ok()?;
    let l = all.iter_mut().find(|l| l["chiave"].as_str().is_some_and(|k| home::same(k, &d)))?;
    let person = people::get(&c, l["persona"].as_i64()?).ok().filter(|p| is(l, p))?;
    let searches = l["catalogo"] == true;
    // once a minute at most: a page asks for many covers
    let now = home::now();
    if l["visto"].as_str().and_then(|v| v.get(..16)) != now.get(..16) { l["visto"] = json!(now); let _ = store(&c, &all); }
    Some(Link { person, searches })
}

// ---- at the computer -----------------------------------------------------------

pub fn link(app: &App, person: i64) -> Res<Value> {
    let c = app.db();
    let p = people::get(&c, person)?;
    let l = links(&c)?.into_iter().find(|l| is(l, &p)).map(|l| json!({ "creato": l["creato"], "visto": l["visto"], "catalogo": l["catalogo"] }));
    drop(c);
    Ok(json!({ "aperta": home::is_open(app), "collegamento": l }))
}
/// A new link takes the place of the one before it, which stops working.
pub fn make(app: &App, person: i64, b: &Value) -> Res<Value> {
    if !home::is_open(app) { return Err(Error::new(409, "La rete di casa è spenta.")); }
    let code = home::hex(&home::random::<16>()?);
    {
        let c = app.db();
        let p = people::get(&c, person)?;
        let mut all: Vec<Value> = links(&c)?.into_iter().filter(|l| !is(l, &p)).collect();
        all.push(json!({ "persona": person, "nata": p["created_at"], "chiave": home::digest(&code), "catalogo": b["catalogo"] == true, "creato": home::now() }));
        store(&c, &all)?;
    }
    Ok(json!({ "codici": home::codes(app, &format!("prestito.html#{code}"))? }))
}
pub fn close(app: &App, person: i64) -> Res<Value> {
    let c = app.db();
    let l: Vec<Value> = links(&c)?.into_iter().filter(|l| l["persona"] != person).collect();
    store(&c, &l)?;
    Ok(json!({}))
}

const ASKED: &str = "SELECT r.*, coalesce(p.nome, r.nome) AS persona, l.titolo, l.copertina, l.tipo_media, x.data_scadenza FROM richieste r LEFT JOIN persone p ON p.id = r.persona_id LEFT JOIN libri l ON l.id = r.libro_id LEFT JOIN prestiti x ON x.id = r.prestito_id";
/// What was asked and waits for an answer, the oldest first.
pub fn waiting(c: &Connection) -> Res<Value> {
    Ok(json!({ "items": rows(c, &format!("{ASKED} WHERE r.stato = 'aperta' AND (r.libro_id IS NULL OR l.deleted_at IS NULL) ORDER BY r.id"), &[])? }))
}
/// Yes or no, with a word if one likes. A yes to more time moves the day; a yes to an item lends it.
pub fn answer(c: &Connection, id: i64, b: &Value) -> Res<()> {
    let r = rows(c, &format!("{ASKED} WHERE r.id = ? AND r.stato = 'aperta'"), &[Sql::Integer(id)])?.into_iter().next().ok_or_else(gone)?;
    let yes = b["accetta"] == true;
    if yes && r["tipo"] == "proroga" {
        let day = b["data_scadenza"].as_str().or(r["fino"].as_str()).filter(|d| catalog::is_date(d)).ok_or_else(|| bad("Data non valida.", "data_scadenza"))?;
        catalog::loan_edit(c, r["prestito_id"].as_i64().ok_or_else(gone)?, &json!({ "data_scadenza": day }))?;
    } else if yes && !r["libro_id"].is_null() {
        catalog::lend(c, &json!({ "libro_id": r["libro_id"], "persona_id": r["persona_id"], "persona": r["persona"], "data_scadenza": b["data_scadenza"] }))?;
    }
    c.execute("UPDATE main.richieste SET stato = ?, risposta = ?, chiusa = datetime('now') WHERE id = ?", params![if yes { "accolta" } else { "rifiutata" }, said(&b["risposta"])?, id])?;
    Ok(())
}
fn said(v: &Value) -> Res<Option<String>> {
    let s = text::trim(v.as_str().unwrap_or("")).to_string();
    if s.chars().count() > 500 { return Err(bad("Il testo può avere al massimo 500 caratteri.", "testo")); }
    Ok(Some(s).filter(|s| !s.is_empty()))
}

// ---- for who has the link ------------------------------------------------------

/// What the outside knows of an item: what is on its cover, and whether it is at home, counted as the catalogue counts it.
fn public() -> String {
    format!("SELECT l.id, l.titolo, l.sottotitolo, l.anno_pubblicazione, l.tipo_media, l.copertina, \
    (SELECT group_concat(nome, ', ') FROM (SELECT a.nome FROM libri_autori j JOIN autori a ON a.id = j.autore_id WHERE j.libro_id = l.id AND j.ruolo IN ('principale', 'co-autore') ORDER BY j.ordine)) AS autori, \
    (NOT l.non_prestare AND {}) AS disponibile", catalog::available())
}

fn page(app: &App, k: &Link) -> Res<Value> {
    let (c, id) = (app.db(), k.person["id"].as_i64().unwrap_or(0));
    let mine = [Sql::Integer(id), Sql::Text(catalog::today())];
    Ok(json!({ "nome": k.person["nome"], "biblioteca": db::setting(&c, "nome")?, "lingua": db::setting(&c, "lingua")?, "catalogo": k.searches,
        "prestiti": rows(&c, &format!("{}, x.id AS prestito, x.data_prestito, x.data_scadenza, coalesce(x.data_scadenza < ?2, 0) AS scaduto FROM prestiti x JOIN libri l ON l.id = x.libro_id WHERE x.persona_id = ?1 AND x.data_restituzione IS NULL AND l.deleted_at IS NULL ORDER BY coalesce(x.data_scadenza, '9999'), x.id", public()), &mine)?,
        "richieste": rows(&c, "SELECT r.id, r.tipo, r.prestito_id, r.testo, r.fino, r.stato, r.risposta, r.created_at, l.titolo FROM richieste r LEFT JOIN libri l ON l.id = r.libro_id WHERE r.persona_id = ? ORDER BY r.stato <> 'aperta', r.id DESC LIMIT 30", &mine[..1])? }))
}
fn search(app: &App, r: &Req) -> Res<Value> {
    let mut q = Req::new("GET", "/api/books?desiderata=0&pubblici=1&per=30", vec![]);
    for (a, b) in [("q", "q"), ("page", "page")] { q.query.insert(b.into(), r.q(a).chars().take(200).collect()); }
    let c = app.db();
    let found = catalog::list(&c, &q, false)?;
    let items = found["items"].as_array().into_iter().flatten().filter_map(|b| rows(&c, &format!("{} FROM libri l WHERE l.id = ?", public()), &[Sql::Integer(b["id"].as_i64()?)]).ok()?.pop()).collect::<Vec<_>>();
    Ok(json!({ "items": items, "total": found["total"], "page": found["page"], "per": found["per"] }))
}
/// Whether this link shows this item: one of theirs, or any that can be searched.
fn sees(app: &App, k: &Link, book: i64) -> bool {
    app.db().query_row("SELECT EXISTS (SELECT 1 FROM libri l WHERE l.id = ?1 AND l.deleted_at IS NULL AND (?3 AND NOT l.is_desiderata OR EXISTS (SELECT 1 FROM prestiti WHERE libro_id = l.id AND persona_id = ?2 AND data_restituzione IS NULL)))",
        params![book, k.person["id"].as_i64(), k.searches], |r| r.get(0)).unwrap_or(false)
}
fn ask(app: &App, k: &Link, b: &Value) -> Res<Value> {
    let (person, words) = (k.person["id"].as_i64().unwrap_or(0), said(&b["testo"])?);
    let book = b["libro_id"].as_i64();
    if book.is_some_and(|i| !k.searches || !sees(app, k, i)) { return Err(gone()); }
    let c = app.db();
    if c.query_row("SELECT count(*) FROM richieste WHERE persona_id = ? AND stato = 'aperta'", [person], |r| r.get::<_, i64>(0))? >= MOST { return Err(Error::new(409, "Ci sono già troppe richieste in attesa di risposta.")); }
    if let Some(loan) = b["prestito"].as_i64() {
        let (of, due): (i64, Option<String>) = c.query_row("SELECT libro_id, data_scadenza FROM prestiti WHERE id = ? AND persona_id = ? AND data_restituzione IS NULL", [loan, person], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.ok_or_else(gone)?;
        let to = b["fino"].as_str().filter(|d| catalog::is_date(d)).ok_or_else(|| bad("Data non valida.", "fino"))?;
        if to < catalog::today().as_str() || due.is_some_and(|d| to <= d.as_str()) { return Err(bad("Scegli un giorno dopo quello del rientro.", "fino")); }
        // the one before is what they no longer ask
        c.execute("DELETE FROM main.richieste WHERE prestito_id = ? AND stato = 'aperta'", [loan])?;
        c.execute("INSERT INTO main.richieste (persona_id, tipo, prestito_id, libro_id, fino, testo) VALUES (?, 'proroga', ?, ?, ?, ?)", params![person, loan, of, to, words])?;
    } else {
        if book.is_none() && words.is_none() { return Err(bad("Scrivi il titolo che cerchi.", "testo")); }
        if book.is_some() && c.query_row("SELECT EXISTS (SELECT 1 FROM richieste WHERE persona_id = ? AND libro_id = ? AND tipo = 'prestito' AND stato = 'aperta')", params![person, book], |r| r.get(0))? { return Err(Error::new(409, "La richiesta c’è già.")); }
        c.execute("INSERT INTO main.richieste (persona_id, tipo, libro_id, testo) VALUES (?, 'prestito', ?, ?)", params![person, book, words])?;
    }
    Ok(json!({ "id": c.last_insert_rowid() }))
}

/// Everything a link can do. What is not here does not exist for it.
pub fn door(app: &App, k: &Link, r: Req) -> Reply {
    let path = r.path.clone();
    let asked = Req::new("GET", &path, vec![]);
    let p = asked.parts().unwrap_or_default();
    // what belongs to the people of the house is not looked at with the eyes of any of them
    let _eyes = readers::As::new(readers::OWNER);
    let said = match (r.method.as_str(), &p[..]) {
        ("GET", ["borrower"]) => page(app, k),
        ("GET", ["borrower", "books"]) if k.searches => search(app, &r),
        ("GET", ["borrower", "covers", id]) if id.parse().is_ok_and(|i| sees(app, k, i)) => return match app.handle_as(readers::OWNER, Req::new("GET", &format!("/api/covers/{id}?mini=1"), vec![])) { Reply::Json(s, mut v) => { if s >= 500 { v["data"] = Value::Null; } Reply::Json(s, v) } f => f },
        ("POST", ["borrower", "ask"]) => r.json().and_then(|b| ask(app, k, &b)),
        // a question nobody has answered yet can be taken back
        ("DELETE", ["borrower", "ask", id]) => app.db().execute("DELETE FROM main.richieste WHERE id = ? AND persona_id = ? AND stato = 'aperta'", params![id.parse::<i64>().unwrap_or(0), k.person["id"].as_i64()]).map_err(Error::from).and_then(|n| if n == 0 { Err(gone()) } else { Ok(json!({})) }),
        _ => Err(gone()),
    };
    match said {
        Ok(v) => Reply::Json(200, v),
        Err(e) => { if e.status >= 500 { app.log(&format!("borrower {path}: {} {}", e.msg, e.data)); } Reply::Json(e.status, json!({ "error": e.msg, "data": if e.status < 500 { e.data } else { Value::Null } })) }
    }
}
