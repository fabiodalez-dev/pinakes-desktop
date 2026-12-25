//! The libraries of others who agreed: searched beside this one, and asked for a loan. Two ways in, both given by them: the
//! personal link of who borrows (borrow.rs), good in the same network, or the address of their public page (site.rs).
use crate::{catalog::{self, rows}, db, isbn, outside, site, text, App, Error, Req, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Map, Value};
use std::{collections::HashMap, sync::{Arc, Mutex}, time::{Duration, Instant}};

/// The codes of the links, by address: they stay on this computer (exchange::KEYS), the friends go in the copies.
pub const CODES: &str = "amici_chiavi";
const MOST: i64 = 50;
const SHOWN: usize = 30;

fn bad(m: &str, field: &str) -> Error { Error::new(422, m).with(json!({ "field": field })) }
fn gone() -> Error { Error::new(404, "Elemento non trovato.") }
fn codes(c: &Connection) -> Res<Map<String, Value>> { Ok(db::setting(c, CODES)?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()) }

struct Friend { id: i64, name: String, at: url::Url, link: bool, code: Option<String> }
fn all(c: &Connection) -> Res<Vec<Friend>> {
    let codes = codes(c)?;
    Ok(rows(c, "SELECT id, nome, indirizzo, tipo FROM amici ORDER BY nome COLLATE NOCASE, id", &[])?.into_iter().filter_map(|f| {
        let at = f["indirizzo"].as_str()?;
        Some(Friend { id: f["id"].as_i64()?, name: f["nome"].as_str()?.into(), at: outside::address(at).ok()?, link: f["tipo"] == "collegamento", code: codes.get(at).and_then(Value::as_str).map(String::from) })
    }).collect())
}
fn one(app: &App, id: i64) -> Res<Friend> { all(&app.db())?.into_iter().find(|f| f.id == id).ok_or_else(gone) }

pub fn list(app: &App) -> Res<Value> {
    Ok(json!({ "items": all(&app.db())?.iter().map(|f| json!({ "id": f.id, "nome": f.name, "indirizzo": f.at.as_str(), "tipo": if f.link { "collegamento" } else { "pagina" }, "manca": f.link && f.code.is_none() })).collect::<Vec<_>>() }))
}

/// What was given: the link with its code, or the page. Of the page any of its addresses is good.
fn read(s: &str) -> Res<(url::Url, Option<String>)> {
    let code = s.trim().split_once('#').map(|(_, c)| c.to_string()).filter(|c| c.len() == 32 && c.bytes().all(|b| b.is_ascii_hexdigit()));
    let mut u = outside::address(s)?;
    if u.path().ends_with("/prestito.html") {
        let code = code.ok_or_else(|| bad("Il collegamento è incompleto: manca il codice finale.", "indirizzo"))?;
        u.set_path("/");
        return Ok((u, Some(code)));
    }
    let p = u.path().to_string();
    let (dir, file) = p.rsplit_once('/').unwrap_or(("", ""));
    let dir = if file.is_empty() || file.contains('.') { dir.strip_suffix("/schede").unwrap_or(dir).to_string() } else { p };
    u.set_path(&format!("{dir}/"));
    Ok((u, None))
}
/// It is tried before it is kept, so that a wrong address is known at once.
pub fn add(app: &App, b: &Value) -> Res<Value> {
    let (at, code) = read(b["indirizzo"].as_str().unwrap_or(""))?;
    let mut f = Friend { id: 0, name: text::collapse(b["nome"].as_str().unwrap_or("")).chars().take(100).collect(), at, link: code.is_some(), code };
    let theirs = if f.link { mine(&f)?["biblioteca"].clone() } else { page(&f, true)?["nome"].clone() };
    if f.name.is_empty() { f.name = said(&theirs, 100).unwrap_or_else(|| f.at.host_str().unwrap_or("").into()); }
    let c = app.db();
    if c.query_row("SELECT count(*) FROM amici", [], |r| r.get::<_, i64>(0))? >= MOST { return Err(Error::new(409, "Ci sono già troppe biblioteche.")); }
    let was: Option<i64> = c.query_row("SELECT id FROM amici WHERE indirizzo = ?", [f.at.as_str()], |r| r.get(0)).optional()?;
    c.execute("INSERT INTO amici (nome, indirizzo, tipo) VALUES (?1, ?2, ?3) ON CONFLICT (indirizzo) DO UPDATE SET nome = ?1, tipo = ?3", params![f.name, f.at.as_str(), if f.link { "collegamento" } else { "pagina" }])?;
    let id = was.unwrap_or_else(|| c.last_insert_rowid());
    let mut k = codes(&c)?;
    match f.code { Some(x) => k.insert(f.at.to_string(), json!(x)), None => k.remove(f.at.as_str()) };
    db::set_setting(&c, CODES, &json!(k).to_string())?;
    Ok(json!({ "id": id }))
}
pub fn remove(app: &App, id: i64) -> Res<Value> {
    let c = app.db();
    let at: String = c.query_row("SELECT indirizzo FROM amici WHERE id = ?", [id], |r| r.get(0)).optional()?.ok_or_else(gone)?;
    c.execute("DELETE FROM amici WHERE id = ?", [id])?;
    let mut k = codes(&c)?;
    k.remove(&at);
    db::set_setting(&c, CODES, &json!(k).to_string())?;
    Ok(json!({}))
}

// ---- asking them ------------------------------------------------------------------

/// Everything that comes from there is text of somebody else: only what is expected, and no longer than expected.
fn said(v: &Value, most: usize) -> Option<String> { v.as_str().map(|s| text::collapse(s).chars().filter(|c| !c.is_control()).take(most).collect::<String>()).filter(|s| !s.is_empty()) }
fn silent() -> Error { Error::new(502, "La biblioteca non risponde: è spenta, o non è raggiungibile da qui.") }

fn call(f: &Friend, method: &str, path: &str, query: &[(&str, &str)], b: Option<&Value>) -> Res<Value> {
    let code = f.code.as_deref().ok_or_else(|| Error::new(409, "Il collegamento non è su questo computer: va incollato di nuovo."))?;
    let mut u = f.at.join(path).map_err(|_| silent())?;
    if !query.is_empty() { u.query_pairs_mut().extend_pairs(query); }
    // it takes changes only from its own pages, and this asks in their place
    let a = outside::ask(method, &u, &[("Cookie", &format!("prestito={code}")), ("Origin", &f.at.origin().ascii_serialization())], b).map_err(|_| silent())?;
    match (a.status, a.json()) {
        (200, Some(v)) if v.is_object() => Ok(v),
        (401 | 403, _) => Err(Error::new(409, "Il collegamento non è più valido: ne serve uno nuovo.")),
        // its own words, when they are of the same program
        (400..500, Some(v)) => Err(Error::new(409, &said(&v["error"], 200).unwrap_or_else(|| "Richiesta non accettata.".into()))),
        _ => Err(silent()),
    }
}
fn mine(f: &Friend) -> Res<Value> {
    let v = call(f, "GET", "api/borrower", &[], None)?;
    if !v["prestiti"].is_array() { return Err(silent()); }
    Ok(v)
}
/// What is on loan from them, and what was answered.
pub fn state(app: &App, id: i64) -> Res<Value> {
    let f = one(app, id)?;
    if !f.link { return Err(gone()); }
    let v = mine(&f)?;
    let some = |k: &str, keep: &dyn Fn(&Value) -> Value| v[k].as_array().into_iter().flatten().take(100).map(keep).collect::<Vec<_>>();
    let day = |x: &Value| x.as_str().filter(|d| catalog::is_date(d)).map(String::from);
    Ok(json!({ "prestiti": some("prestiti", &|x| json!({ "titolo": said(&x["titolo"], 300), "autori": said(&x["autori"], 300), "data_scadenza": day(&x["data_scadenza"]), "scaduto": x["scaduto"] == 1 })),
        "richieste": some("richieste", &|x| json!({ "titolo": said(&x["titolo"], 300).or_else(|| said(&x["testo"], 300)), "stato": (["aperta", "accolta", "rifiutata"].into_iter().find(|s| x["stato"] == *s)), "risposta": said(&x["risposta"], 500) })) }))
}
/// Asks for an item. It is said to them in the words written here, and nothing else about this library.
pub fn borrow(app: &App, id: i64, b: &Value) -> Res<Value> {
    let f = one(app, id)?;
    let book = b["libro"].as_i64().filter(|_| f.link).ok_or_else(gone)?;
    call(&f, "POST", "api/borrower/ask", &[], Some(&json!({ "libro_id": book, "testo": b["testo"].as_str().unwrap_or("") })))?;
    Ok(json!({}))
}

/// The list of a public page, kept a little: every letter searched would fetch it all again.
fn page(f: &Friend, now: bool) -> Res<Arc<Value>> {
    type Kept = Mutex<HashMap<String, (Instant, Arc<Value>)>>;
    static KEPT: std::sync::LazyLock<Kept> = std::sync::LazyLock::new(Default::default);
    let mut u = f.at.clone();
    if !now { if let Some((t, v)) = KEPT.lock().unwrap_or_else(|e| e.into_inner()).get(u.as_str()) { if t.elapsed() < Duration::from_secs(600) { return Ok(v.clone()); } } }
    u = u.join(site::LIST).map_err(|_| silent())?;
    let a = outside::ask("GET", &u, &[], None).map_err(|_| silent())?;
    let v = a.json().filter(|v| a.status == 200 && v["formato"] == site::MARK && v["titoli"].is_array()).ok_or_else(|| bad("A questo indirizzo non c’è una pagina pubblica di Pinakes.", "indirizzo"))?;
    let v = Arc::new(v);
    let mut k = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    k.retain(|_, (t, _)| t.elapsed() < Duration::from_secs(600));
    if k.len() < 10 { k.insert(f.at.to_string(), (Instant::now(), v.clone())); }
    Ok(v)
}
fn find(f: &Friend, q: &str) -> Res<Value> {
    let row = |x: &Value, by: Value, free: Value| json!({ "id": x["id"].as_i64(), "titolo": said(&x["titolo"], 300), "autori": said(&x["autori"], 300), "anno": x[if f.link { "anno_pubblicazione" } else { "anno" }].as_i64(), "editore": by, "disponibile": free });
    if f.link {
        let v = call(f, "GET", "api/borrower/books", &[("q", q)], None)?;
        let items: Vec<Value> = v["items"].as_array().into_iter().flatten().take(SHOWN).map(|x| row(x, Value::Null, json!(x["disponibile"] == 1 || x["disponibile"] == true))).collect();
        return Ok(json!({ "total": v["total"].as_u64().unwrap_or(items.len() as u64), "items": items }));
    }
    let v = page(f, false)?;
    let code = isbn::typed(q).map(|i| isbn::variants(&i));
    let words: Vec<String> = text::fold(q).split_whitespace().map(String::from).collect();
    let found: Vec<&Value> = v["titoli"].as_array().into_iter().flatten().filter(|x| x["desiderato"] != true).filter(|x| match &code {
        Some((a, b)) => x["isbn"].as_str().is_some_and(|i| [a, b].into_iter().flatten().any(|c| c == i)),
        None => { let s = text::fold(&format!("{} {}", x["titolo"].as_str().unwrap_or(""), x["autori"].as_str().unwrap_or(""))); words.iter().all(|w| s.contains(w.as_str())) }
    }).collect();
    // whether it is at home a page written some time ago cannot say
    Ok(json!({ "total": found.len(), "items": found.iter().take(SHOWN).map(|x| { let mut r = row(x, json!(said(&x["editore"], 200)), Value::Null); r["pagina"] = json!(x["id"].as_u64().and_then(|i| f.at.join(&format!("schede/{i}.html")).ok()).map(|u| u.to_string())); r }).collect::<Vec<_>>() }))
}
/// All of them at once, each with its answer or why there is none.
pub fn search(app: &App, r: &Req) -> Res<Value> {
    let q: String = text::trim(r.q("q")).chars().take(200).collect();
    if q.is_empty() { return Ok(json!({ "items": [] })); }
    let friends = all(&app.db())?;
    let items: Vec<Value> = std::thread::scope(|s| {
        let asked: Vec<_> = friends.iter().map(|f| (f, std::thread::Builder::new().spawn_scoped(s, || find(f, &q)))).collect();
        asked.into_iter().map(|(f, t)| {
            let got = t.ok().and_then(|t| t.join().ok()).unwrap_or_else(|| Err(silent()));
            let mut v = match got { Ok(v) => v, Err(e) => json!({ "errore": e.msg, "items": [], "total": 0 }) };
            v["amico"] = json!({ "id": f.id, "nome": f.name, "tipo": if f.link { "collegamento" } else { "pagina" } });
            v
        }).collect()
    });
    Ok(json!({ "items": items }))
}
