//! The doors of the e-readers on the home network: the catalogue their programs read (OPDS). Every reader has a key of
//! its own, made here, shown once and taken back when one likes. With no key given the door is not there.
use crate::{db, home, opds, App, Error, Reply, Req, Res};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::net::IpAddr;

pub const KEPT: &str = "lettori_accessi";
const MOST: usize = 20;
/// Letters that are not taken for one another on the small keyboard of a reader.
const LETTERS: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";

fn all(c: &Connection) -> Res<Vec<Value>> { Ok(db::setting(c, KEPT)?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()) }
fn store(c: &Connection, l: &[Value]) -> Res<()> { db::set_setting(c, KEPT, &json!(l).to_string()) }
/// What the page shows of them: never the key, nor what is kept to know it.
pub fn list(c: &Connection) -> Res<Vec<Value>> { Ok(all(c)?.into_iter().map(|mut a| { a.as_object_mut().map(|o| o.remove("chiave")); a }).collect()) }

/// Twelve letters to type: with few tries a minute nobody finds them by trying.
fn password() -> Res<String> {
    let mut s = String::new();
    while s.len() < 14 {
        for b in home::random::<32>()?.into_iter().filter(|b| (*b as usize) < 256 / LETTERS.len() * LETTERS.len()) {
            if s.len() == 4 || s.len() == 9 { s.push('-'); }
            if s.len() < 14 { s.push(LETTERS[b as usize % LETTERS.len()] as char); }
        }
    }
    Ok(s)
}
/// As it was typed: capitals and dashes are those of a keyboard.
fn plain(s: &str) -> String { s.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect() }

/// A new key: this is the only time it is told.
pub fn add(app: &App, b: &Value) -> Res<String> {
    let name = home::name(b["nome"].as_str().unwrap_or(""));
    if name.is_empty() { return Err(Error::new(422, "Scrivi il nome.").with(json!({ "field": "nome" }))); }
    let key = password()?;
    let c = app.db();
    let mut l = all(&c)?;
    if l.len() >= MOST { return Err(Error::new(409, "Numero massimo di lettori raggiunto.")); }
    l.push(json!({ "id": home::hex(&home::random::<6>()?), "tipo": "opds", "nome": name, "chiave": home::digest(&plain(&key)), "creato": home::now() }));
    store(&c, &l)?;
    Ok(key)
}
pub fn drop(app: &App, id: &str) -> Res<()> {
    let c = app.db();
    let mut l = all(&c)?;
    let n = l.len();
    l.retain(|a| a["id"] != id);
    if l.len() == n { return Err(home::gone()); }
    store(&c, &l)
}

/// Whether an address is of these doors.
pub fn mine(url: &str) -> bool { let p = url.split('?').next().unwrap_or(""); p == "/opds" || p.starts_with("/opds/") }
/// Who is asking. 401 without a key, 403 with a wrong one, 404 when the door is not there.
pub fn known(app: &App, from: IpAddr, auth: &str) -> Res<Value> {
    let c = app.db();
    let mut l = all(&c)?;
    if !l.iter().any(|a| a["tipo"] == "opds") { return Err(home::gone()); }
    let said = auth.split_once(' ').filter(|x| x.0.eq_ignore_ascii_case("basic")).and_then(|x| { use base64::Engine; base64::engine::general_purpose::STANDARD.decode(x.1.trim()).ok() });
    let Some(said) = said else { return Err(Error::new(401, "La password manca o non è valida.")) };
    // the name can be any: some programs do not leave it empty
    let key = home::digest(&plain(String::from_utf8_lossy(&said).split_once(':').map_or("", |x| x.1)));
    let a = l.iter_mut().find(|a| a["tipo"] == "opds" && a["chiave"].as_str().is_some_and(|k| home::same(k, &key))).ok_or_else(|| Error::new(403, "La password manca o non è valida."))?;
    let t = home::now();
    // once a minute at most
    let fresh = a["visto"].as_str().is_none_or(|v| v.get(..16) != t.get(..16));
    if fresh { a["visto"] = json!(t); a["ip"] = json!(from.to_string()); }
    let out = a.clone();
    if fresh { store(&c, &l)?; }
    Ok(out)
}
pub fn answer(app: &App, mut r: Req) -> Reply {
    // the same reading of the address as everywhere else
    r.path = format!("/api{}", r.path.trim_end_matches('/'));
    let done = match r.parts() { Some(p) if r.method == "GET" => opds::route(app, &p[1..], &r), _ => Err(home::gone()) };
    done.unwrap_or_else(|e| Reply::Json(e.status, json!({ "error": e.msg })))
}
