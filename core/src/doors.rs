//! The doors of the e-readers on the home network: the catalogue their programs read (OPDS), and what a Kobo asks. Every reader has a key of
//! its own, made here, shown once and taken back when one likes. With no key given the door is not there.
use crate::{db, readers, home, kobo, opds, App, Error, Reply, Req, Res};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::net::IpAddr;

pub const KEPT: &str = "lettori_accessi";
pub const KOBO: &str = "/kobo/";
const MOST: usize = 20;
/// Letters that are not taken for one another on the small keyboard of a reader.
const LETTERS: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";

fn all(c: &Connection) -> Res<Vec<Value>> { Ok(db::setting(c, KEPT)?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()) }
fn store(c: &Connection, l: &[Value]) -> Res<()> { db::set_setting(c, KEPT, &json!(l).to_string()) }
/// What the page shows of them, and whose they are: never the key, nor what is kept to know it.
pub fn list(c: &Connection) -> Res<Vec<Value>> { all(c)?.into_iter().map(|mut a| {
    let of = a["lettore"].as_str().map(|k| readers::coded(c, k)).transpose()?.map(|r| r.map_or(Value::Null, |r| r["nome"].clone()));
    if let Some(o) = a.as_object_mut() { o.remove("chiave"); o.remove("lettore"); if let Some(n) = of { o.insert("persona".into(), n); } }
    Ok(a)
}).collect::<Res<_>>() }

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
    let mine = b["tipo"] == "kobo";
    // a Kobo has it written by the cable, and carries it in the address
    let key = if mine { home::hex(&home::random::<16>()?) } else { password()? };
    let c = app.db();
    let mut l = all(&c)?;
    if l.len() >= MOST { return Err(Error::new(409, "Numero massimo di lettori raggiunto.")); }
    let mut a = json!({ "id": home::hex(&home::random::<6>()?), "tipo": if mine { "kobo" } else { "opds" }, "nome": name, "chiave": home::digest(&plain(&key)), "creato": home::now() });
    // of a person: it finds what they may see, and what is read there is their reading
    if let Some(i) = b["lettore"].as_i64() { a["lettore"] = readers::get(&c, i)?["codice"].clone(); }
    if mine { a["raccolte"] = json!(lists(&c, b)?); }
    l.push(a);
    store(&c, &l)?;
    Ok(key)
}
/// The collections a Kobo takes, among those there are.
fn lists(c: &Connection, b: &Value) -> Res<Vec<i64>> {
    let l: Vec<i64> = b["raccolte"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
    if l.len() > 500 || !kobo::exists(c, &l)? { return Err(Error::new(422, "Valore non valido.").with(json!({ "field": "raccolte" }))); }
    Ok(l)
}
/// What a Kobo takes from now on, or everything once more.
pub fn change(app: &App, id: &str, b: &Value) -> Res<()> {
    let c = app.db();
    let mut l = all(&c)?;
    let a = l.iter_mut().find(|a| a["id"] == id && a["tipo"] == "kobo").ok_or_else(home::gone)?;
    if b["raccolte"].is_array() { a["raccolte"] = json!(lists(&c, b)?); }
    if b["di_nuovo"] == true { kobo::forget(&c, id)?; }
    store(&c, &l)
}
/// The key of a Kobo just made, told back by the page to be written on the reader.
pub fn whole(app: &App, key: &str) -> Res<bool> { let d = home::digest(&plain(key)); Ok(all(&app.db())?.iter().any(|a| a["tipo"] == "kobo" && a["chiave"].as_str().is_some_and(|k| home::same(k, &d)))) }
pub fn drop(app: &App, id: &str) -> Res<()> {
    let c = app.db();
    let mut l = all(&c)?;
    let n = l.len();
    l.retain(|a| a["id"] != id);
    if l.len() == n { return Err(home::gone()); }
    kobo::forget(&c, id)?;
    store(&c, &l)
}

/// Who no longer lives here takes their keys away with them.
pub fn without(c: &Connection, code: &str) -> Res<()> {
    let (gone, l): (Vec<_>, Vec<_>) = all(c)?.into_iter().partition(|a| a["lettore"] == code);
    if gone.is_empty() { return Ok(()); }
    for a in &gone { kobo::forget(c, a["id"].as_str().unwrap_or(""))?; }
    store(c, &l)
}

/// Whether an address is of these doors.
pub fn mine(url: &str) -> bool { let p = url.split('?').next().unwrap_or(""); p == "/opds" || p.starts_with("/opds/") || p.starts_with(KOBO) }
/// Who is asking. 401 without a key, 403 with a wrong one, 404 when the door is not there.
pub fn known(app: &App, from: IpAddr, url: &str, auth: &str) -> Res<Value> {
    let c = app.db();
    let mut l = all(&c)?;
    let on = url.strip_prefix(KOBO).map(|k| k.split(['/', '?']).next().unwrap_or(""));
    let kind = if on.is_some() { "kobo" } else { "opds" };
    if !l.iter().any(|a| a["tipo"] == kind) { return Err(home::gone()); }
    let said = auth.split_once(' ').filter(|x| x.0.eq_ignore_ascii_case("basic")).and_then(|x| { use base64::Engine; base64::engine::general_purpose::STANDARD.decode(x.1.trim()).ok() });
    // the name can be any: some programs do not leave it empty
    let said = on.map(String::from).or_else(|| String::from_utf8_lossy(&said?).split_once(':').map(|x| x.1.into()));
    let Some(said) = said else { return Err(Error::new(401, "La password manca o non è valida.")) };
    let key = home::digest(&plain(&said));
    let a = l.iter_mut().find(|a| a["tipo"] == kind && a["chiave"].as_str().is_some_and(|k| home::same(k, &key))).ok_or_else(|| Error::new(if on.is_some() { 401 } else { 403 }, "La password manca o non è valida."))?;
    let t = home::now();
    // once a minute at most
    let fresh = a["visto"].as_str().is_none_or(|v| v.get(..16) != t.get(..16));
    if fresh { a["visto"] = json!(t); a["ip"] = json!(from.to_string()); }
    let out = a.clone();
    if fresh { store(&c, &l)?; }
    Ok(out)
}
/// `host` as the reader called it, `token` what a Kobo was told to say the next time. With the answer, what goes in its head.
pub fn answer(app: &App, a: &Value, host: &str, token: &str, mut r: Req) -> (Reply, String) {
    let no = |s: u16, e: &str| (Reply::Json(s, json!({ "error": e })), String::new());
    let who = match a["lettore"].as_str().map(|k| readers::coded(&app.db(), k)) {
        None => readers::FAR,
        Some(Ok(Some(r))) => readers::Who { id: r["id"].as_i64().unwrap_or(-1), limited: r["livello"] != "gestisce", away: true },
        // of somebody this library does not know: nothing, rather than what somebody else sees
        _ => return no(404, &home::gone().msg),
    };
    let _eyes = readers::As::new(who);
    // the same reading of the address as everywhere else
    r.path = format!("/api{}", r.path.trim_end_matches('/'));
    let done = match (r.parts(), a["tipo"].as_str()) {
        (Some(p), Some("kobo")) if p.len() > 1 => kobo::route(app, a, &format!("http://{host}{KOBO}{}", p[1]), &p[2..], &r, token),
        (Some(p), Some("opds")) if r.method == "GET" => opds::route(app, &p[1..], &r).map(|r| (r, String::new())),
        _ => Err(home::gone()),
    };
    // the address of a Kobo has its key in it: it is not written in the log
    done.unwrap_or_else(|e| { if e.status >= 500 { app.log(&format!("e-reader {}: {} {}", a["nome"], e.msg, e.data["detail"])); } no(e.status, &e.msg) })
}
