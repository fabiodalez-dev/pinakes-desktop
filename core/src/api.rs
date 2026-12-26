//! The library for the programs of whoever keeps it. Off until it is turned on, and then only with a key made here: for
//! reading, or for writing too. The table below is all there is: it opens the addresses and it writes their description,
//! so that nothing answers without being described. It passes through the door of home.rs.
use crate::{catalog, db, home, App, Error, Reply, Req, Res};
use rusqlite::Connection;
use serde_json::{json, Map, Value};

const ON: &str = "api_accesa";
const TOKENS: &str = "api_chiavi";
const MOST: usize = 30;

/// One address: method, path, whether it needs a key that writes, what it does, what can be asked in the query, and the
/// fields of the body when it takes one ("Item" is the whole item).
struct End { m: &'static str, p: &'static str, writes: bool, what: &'static str, q: &'static [(&'static str, &'static str)], body: &'static [(&'static str, &'static str)] }
const fn read(p: &'static str, what: &'static str, q: &'static [(&'static str, &'static str)]) -> End { End { m: "GET", p, writes: false, what, q, body: &[] } }
const fn write(m: &'static str, p: &'static str, what: &'static str, body: &'static [(&'static str, &'static str)]) -> End { End { m, p, writes: true, what, q: &[], body } }
const ITEM: &[(&str, &str)] = &[("Item", "")];
const PAGE: (&str, &str) = ("page", "Page number, from 1");
const PER: (&str, &str) = ("per", "Items on a page, 1 to 200");
const ALL: [End; 23] = [
    read("/books", "The items of the collection, wanted ones included, a page at a time", &[("q", "Words of the title, authors, publisher or description"), ("tipo", "Kind of item: libro, disco, dvd, fumetto…"), ("stato", "Reading state: da_leggere, in_lettura, letto, abbandonato"), ("desiderata", "0 only what is at home, 1 only what is wanted"), ("disponibili", "1 only titles with at least one copy at home, excluding wishes, lost copies and active loans"), ("autore", "Number of an author"), ("editore", "Number of a publisher"), ("genere", "Number of a genre"), ("collana", "Number of a series"), ("posizione", "Number of a place"), ("tag", "Number of a tag"), ("raccolta", "Number of a collection"), ("sort", "titolo, autore, anno, voto, letto, collana, posizione; the last added first when absent"), ("dir", "asc or desc"), PAGE, PER]),
    read("/books/{id}", "One item with everything about it", &[]),
    write("POST", "/books", "Adds an item. Only the title is required", ITEM),
    write("PUT", "/books/{id}", "Changes the fields given and leaves the others", ITEM),
    write("DELETE", "/books/{id}", "Moves an item to the bin", &[]),
    read("/covers/{id}", "The cover of an item, as a picture", &[("mini", "1 for a small one")]),
    read("/owned", "Whether an ISBN or a barcode is already in the library", &[("isbn", "The code")]),
    End { m: "GET", p: "/lookup", writes: true, what: "Asks the online catalogues what a code is of. It adds nothing: the answer can be sent to POST /books", q: &[("isbn", "ISBN or barcode"), ("tipo", "disco for a record")], body: &[] },
    read("/authors", "The authors", &[("q", "Words of the name")]),
    read("/authors/{id}", "One author", &[]),
    read("/publishers", "The publishers", &[("q", "Words of the name")]),
    read("/genres", "The genres, as a tree", &[]),
    read("/series", "The series", &[("q", "Words of the name")]),
    read("/shelves", "The places", &[]),
    read("/tags", "The tags", &[]),
    read("/collections", "The collections", &[]),
    read("/collections/{id}", "One collection", &[]),
    read("/loans", "The loans", &[("stato", "aperti, scaduti or chiusi"), ("q", "Person, title or note"), ("libro", "Number of an item")]),
    write("POST", "/loans", "Lends an item", &[("libro_id", "integer"), ("persona", "string"), ("data_prestito", "date"), ("data_scadenza", "date"), ("note", "string")]),
    write("POST", "/loans/{id}/return", "Records that an item came back", &[("data", "date")]),
    read("/stats", "The figures of the library and of the reading", &[("anno", "Year")]),
    read("/periodicals", "The periodicals", &[("q", "Words of the title")]),
    read("/export", "The whole collection as a file", &[("formato", "completo (CSV with every field) or librarything (TSV)")]),
];

fn tokens(c: &Connection) -> Res<Vec<Value>> { Ok(db::setting(c, TOKENS)?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()) }
fn store(c: &Connection, l: &[Value]) -> Res<()> { db::set_setting(c, TOKENS, &json!(l).to_string()) }
pub fn on(app: &App) -> bool { db::setting(&app.db(), ON).ok().flatten().as_deref() == Some("1") }
fn gone() -> Error { Error::new(404, "Elemento non trovato.") }

// ---- at the computer -----------------------------------------------------------

pub fn route(app: &App, m: &str, path: &[&str], r: &Req) -> Res<Value> {
    let mut fresh = Value::Null;
    match (m, path) {
        ("GET", []) => {}
        ("PUT", []) => {
            let yes = r.json()?["accesa"] == true;
            db::set_setting(&app.db(), ON, if yes { "1" } else { "" })?;
            if let Err(e) = home::settle(app) { db::set_setting(&app.db(), ON, "")?; return Err(e); }
        }
        ("POST", ["tokens"]) => {
            let b = r.json()?;
            let name: String = crate::text::collapse(b["nome"].as_str().unwrap_or("")).chars().filter(|c| !c.is_control()).take(60).collect();
            if name.is_empty() { return Err(Error::new(422, "Scrivi il nome.").with(json!({ "field": "nome" }))); }
            let key = format!("pnk_{}", home::hex(&home::random::<32>()?));
            let c = app.db();
            let mut all = tokens(&c)?;
            if all.len() >= MOST { return Err(Error::new(409, "Le chiavi sono già troppe: revocane una che non serve più.")); }
            all.push(json!({ "id": home::hex(&home::random::<6>()?), "nome": name, "scrive": b["scrive"] == true, "chiave": home::digest(&key), "creato": home::now() }));
            store(&c, &all)?;
            fresh = json!(key);
        }
        ("DELETE", ["tokens", id]) => {
            let c = app.db();
            let mut all = tokens(&c)?;
            let n = all.len();
            all.retain(|t| t["id"] != *id);
            if all.len() == n { return Err(gone()); }
            store(&c, &all)?;
        }
        _ => return Err(gone()),
    }
    let list: Vec<Value> = tokens(&app.db())?.into_iter().map(|mut t| { t.as_object_mut().map(|o| o.remove("chiave")); t }).collect();
    Ok(json!({ "accesa": on(app), "chiavi": list, "nuova": fresh, "indirizzo": home::place(app) + "api/v1", "rete": home::is_open(app) }))
}

// ---- from the network ----------------------------------------------------------

/// A key that is good, and whether it writes.
pub struct Key { pub writes: bool }
pub fn known(app: &App, head: &str) -> Option<Key> {
    let k = head.strip_prefix("Bearer ").map(str::trim).filter(|k| k.starts_with("pnk_") && k.len() == 68)?;
    let (c, d) = (app.db(), home::digest(k));
    let mut all = tokens(&c).ok()?;
    let t = all.iter_mut().find(|t| t["chiave"].as_str().is_some_and(|x| home::same(x, &d)))?;
    let writes = t["scrive"] == true;
    let now = home::now();
    if t["visto"].as_str().and_then(|v| v.get(..16)) != now.get(..16) { t["visto"] = json!(now); let _ = store(&c, &all); }
    Some(Key { writes })
}

/// "/api/v1/books/3" is "/api/books/3" of the library, when the table has it and the key may.
pub fn door(app: &App, k: &Key, r: Req) -> Reply {
    let refuse = |e: Error| Reply::Json(e.status, json!({ "error": e.msg, "data": Value::Null }));
    let Some(p) = r.parts() else { return refuse(gone()) };
    if r.method == "GET" && p[..] == ["v1", "openapi.json"] { return Reply::Json(200, description(app)); }
    let fits = |e: &&End| { let want: Vec<&str> = e.p[1..].split('/').collect(); want.len() == p.len() - 1 && want.iter().zip(&p[1..]).all(|(w, x)| if *w == "{id}" { x.parse::<u32>().is_ok() } else { w == x }) };
    let here: Vec<&End> = ALL.iter().filter(fits).collect();
    if here.is_empty() { return refuse(gone()); }
    let Some(e) = here.into_iter().find(|e| e.m == r.method) else { return refuse(Error::new(405, "Dati non validi.")) };
    if e.writes && !k.writes { return refuse(Error::new(403, "Questa chiave permette solo la lettura.")); }
    let mut r = Req { path: r.path.replacen("/api/v1/", "/api/", 1), ..r };
    // only what is described can be asked
    r.query.retain(|k, _| e.q.iter().any(|q| q.0 == k));
    match app.handle_as(crate::readers::FAR, r) { Reply::Json(s, mut v) => { if s >= 500 { v["data"] = Value::Null; } Reply::Json(s, v) } f => f }
}

/// The same table, as programs read it.
pub fn description(app: &App) -> Value {
    let mut paths = Map::new();
    for e in &ALL {
        let mut par: Vec<Value> = e.q.iter().map(|(n, d)| json!({ "name": n, "in": "query", "description": d, "schema": { "type": "string" } })).collect();
        if e.p.contains("{id}") { par.insert(0, json!({ "name": "id", "in": "path", "required": true, "schema": { "type": "integer" } })); }
        let mut o = json!({ "summary": e.what, "operationId": format!("{}{}", e.m.to_lowercase(), e.p.replace(['/', '{', '}'], "_")), "parameters": par,
            "responses": { if e.m == "POST" && !e.p.contains("{id}") { "201" } else { "200" }: { "description": "Done" }, "401": { "$ref": "#/components/responses/Error" }, "404": { "$ref": "#/components/responses/Error" }, "422": { "$ref": "#/components/responses/Error" } } });
        if e.writes { o["description"] = json!("Needs a key that can write."); o["responses"]["403"] = json!({ "$ref": "#/components/responses/Error" }); }
        if !e.body.is_empty() {
            let of = if e.body[0].0 == "Item" { json!({ "$ref": "#/components/schemas/Item" }) } else {
                json!({ "type": "object", "properties": e.body.iter().map(|(n, t)| (n.to_string(), if *t == "date" { json!({ "type": "string", "format": "date" }) } else { json!({ "type": t }) })).collect::<Map<_, _>>() })
            };
            o["requestBody"] = json!({ "content": { "application/json": { "schema": of } } });
        }
        paths.entry(e.p).or_insert_with(|| json!({}))[e.m.to_lowercase()] = o;
    }
    let mut item = catalog::described();
    item.insert("autori".into(), json!({ "type": "array", "items": { "type": "object", "properties": { "nome": { "type": "string" }, "ruolo": { "type": "string" } } } }));
    for k in ["editori", "tag"] { item.insert(k.into(), json!({ "type": "array", "items": { "type": "string" } })); }
    item.insert("collana".into(), json!({ "type": "string" }));
    json!({ "openapi": "3.1.0", "info": { "title": "Pinakes Desktop", "version": env!("CARGO_PKG_VERSION"), "description": "The library of this computer. Every request carries a key made in the settings. Answers are JSON; an error has the field error, with a sentence in Italian." },
        "servers": [{ "url": home::place(app) + "api/v1" }], "security": [{ "key": [] }], "paths": paths,
        "components": { "securitySchemes": { "key": { "type": "http", "scheme": "bearer" } }, "schemas": { "Item": { "type": "object", "properties": item } },
            "responses": { "Error": { "description": "What went wrong", "content": { "application/json": { "schema": { "type": "object", "properties": { "error": { "type": "string" } } } } } } } } })
}
