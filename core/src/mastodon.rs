//! A Mastodon account: the start and the end of a book told to others, when the person who reads presses the button. The
//! program prepares the words and never publishes by itself. Each person at the computer has their own account.
use crate::{db, outside, readers, text, App, Error, Res};
use serde_json::{json, Value};

/// Address, key, account and preferences, on this computer only (exchange::of_here).
const HERE: &str = "mastodon";
pub const SEEN: [&str; 4] = ["public", "unlisted", "private", "direct"];

fn bad(m: &str, field: &str) -> Error { Error::new(422, m).with(json!({ "field": field })) }
fn silent() -> Error { Error::new(502, "Il server Mastodon non risponde.") }
fn kept(app: &App) -> Res<Value> { let c = app.db(); Ok(db::setting(&c, &readers::mine(&c, HERE)?)?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null)) }
fn keep(app: &App, v: &Value) -> Res<()> { let c = app.db(); db::set_setting(&c, &readers::mine(&c, HERE)?, &if v.is_null() { String::new() } else { v.to_string() }) }

fn call(at: &str, key: &str, m: &str, path: &str, once: &str, b: Option<&Value>) -> Res<Value> {
    let u = outside::address(at)?.join(path).map_err(|_| silent())?;
    let token = format!("Bearer {key}");
    let mut heads = vec![("Authorization", token.as_str())];
    if !once.is_empty() { heads.push(("Idempotency-Key", once)); }
    let a = outside::ask(m, &u, &heads, b).map_err(|_| silent())?;
    match a.status {
        200 => a.json().ok_or_else(|| bad("A questo indirizzo non risponde un server Mastodon.", "indirizzo")),
        401 | 403 => Err(bad("Il server rifiuta il token: servono i permessi read:accounts e write:statuses.", "chiave")),
        422 => Err(bad("Il server rifiuta il testo.", "testo")),
        429 => Err(Error::new(429, "Troppe richieste: riprova più tardi.")),
        404 | 300..=399 => Err(bad("A questo indirizzo non risponde un server Mastodon.", "indirizzo")),
        _ => Err(silent()),
    }
}

/// Everything but the key.
pub fn state(app: &App) -> Res<Value> {
    let mut k = kept(app)?;
    if let Some(o) = k.as_object_mut() { o.remove("chiave"); }
    Ok(json!({ "conto": k }))
}
pub fn connect(app: &App, b: &Value) -> Res<Value> {
    let mut at = outside::address(b["indirizzo"].as_str().unwrap_or(""))?;
    at.set_path("/");
    let key = text::trim(b["chiave"].as_str().unwrap_or("")).to_string();
    if key.is_empty() || key.len() > 500 || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)) { return Err(bad("Token non valido.", "chiave")); }
    let me = call(at.as_str(), &key, "GET", "api/v1/accounts/verify_credentials", "", None)?;
    let name: String = me["username"].as_str().unwrap_or("").chars().filter(|c| c.is_alphanumeric() || "_.-".contains(*c)).take(100).collect();
    if name.is_empty() { return Err(bad("A questo indirizzo non risponde un server Mastodon.", "indirizzo")); }
    // how long a post can be is said by the server; the usual measure when it does not
    let long = call(at.as_str(), &key, "GET", "api/v2/instance", "", None).ok().and_then(|v| v["configuration"]["statuses"]["max_characters"].as_i64()).filter(|n| (1..=100_000).contains(n)).unwrap_or(500);
    keep(app, &json!({ "indirizzo": at.as_str(), "chiave": key, "nome": format!("@{name}@{}", at.host_str().unwrap_or("")), "massimo": long, "proponi": false, "visibilita": "unlisted" }))?;
    state(app)
}
/// Whether the words are proposed when a book is begun or finished, and who sees them.
pub fn prefer(app: &App, b: &Value) -> Res<Value> {
    let mut k = kept(app)?;
    if k.is_null() { return Err(Error::new(409, "Nessun account Mastodon collegato.")); }
    if let Some(y) = b["proponi"].as_bool() { k["proponi"] = json!(y); }
    if let Some(v) = b.get("visibilita") { if !v.as_str().is_some_and(|v| SEEN.contains(&v)) { return Err(bad("Valore non valido.", "visibilita")); } k["visibilita"] = v.clone(); }
    keep(app, &k)?;
    state(app)
}
pub fn forget(app: &App) -> Res<Value> { keep(app, &Value::Null)?; state(app) }

pub fn publish(app: &App, b: &Value) -> Res<Value> {
    let k = kept(app)?;
    let (Some(at), Some(key)) = (k["indirizzo"].as_str(), k["chiave"].as_str()) else { return Err(Error::new(409, "Nessun account Mastodon collegato.")) };
    let words = text::trim(b["testo"].as_str().unwrap_or(""));
    if words.is_empty() { return Err(bad("Il testo è obbligatorio.", "testo")); }
    if words.chars().count() as i64 > k["massimo"].as_i64().unwrap_or(500) { return Err(bad("Il testo è troppo lungo per questo server.", "testo")); }
    let seen = b["visibilita"].as_str().filter(|v| SEEN.contains(v)).ok_or_else(|| bad("Valore non valido.", "visibilita"))?;
    // the same proposal sent twice is published once
    let once = b["volta"].as_str().filter(|v| (8..=64).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')).ok_or_else(|| bad("Valore non valido.", "volta"))?;
    let r = call(at, key, "POST", "api/v1/statuses", once, Some(&json!({ "status": words, "visibility": seen })))?;
    // opened with a click: only a page of that server
    Ok(json!({ "url": r["url"].as_str().filter(|u| url::Url::parse(u).is_ok_and(|u| Some(u.origin()) == url::Url::parse(at).ok().map(|a| a.origin()))) }))
}
