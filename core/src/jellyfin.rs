//! A Jellyfin server of the owner: which of the films, series, records and audiobooks here can be seen or heard there. It is
//! only read; what is kept of it is the number each item has there, chosen by the owner one proposal at a time.
use crate::{catalog::{self, rows}, db, outside, routes, services, text, App, Error, Res};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::HashMap;

/// Address, key and name of the server: on this computer only (exchange::KEYS).
const HERE: &str = "jellyfin";
const PAGE: usize = 500;
const MOST: usize = 50_000;
const KINDS: [(&str, &str); 4] = [("Movie", "dvd"), ("Series", "dvd"), ("MusicAlbum", "disco"), ("AudioBook", "audiolibro")];

fn silent() -> Error { Error::new(502, "Il server non risponde: è spento, o non è raggiungibile da qui.") }
fn bad(m: &str, field: &str) -> Error { Error::new(422, m).with(json!({ "field": field })) }
fn kept(c: &Connection) -> Res<Value> { Ok(db::setting(c, HERE)?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null)) }
fn said(v: &Value, most: usize) -> String { text::collapse(v.as_str().unwrap_or("")).chars().filter(|c| !c.is_control()).take(most).collect() }

fn call(at: &str, key: &str, path: &str, q: &[(&str, &str)]) -> Res<Value> {
    let mut u = outside::address(at)?.join(path).map_err(|_| silent())?;
    if !q.is_empty() { u.query_pairs_mut().extend_pairs(q); }
    // in a header, so that it is not in the logs of the server
    let a = outside::ask("GET", &u, &[("Authorization", &format!("MediaBrowser Token=\"{key}\""))], None).map_err(|_| silent())?;
    match a.status {
        200 => a.json().ok_or_else(|| bad("A questo indirizzo non risponde un server Jellyfin.", "indirizzo")),
        401 | 403 => Err(bad("Il server rifiuta la chiave.", "chiave")),
        404 | 300..=399 => Err(bad("A questo indirizzo non risponde un server Jellyfin.", "indirizzo")),
        _ => Err(silent()),
    }
}

pub fn state(app: &App) -> Res<Value> {
    let c = app.db();
    let k = kept(&c)?;
    let n: i64 = c.query_row("SELECT count(*) FROM identificatori i JOIN libri l ON l.id = i.libro_id WHERE i.schema = 'jellyfin' AND l.deleted_at IS NULL", [], |r| r.get(0))?;
    Ok(json!({ "indirizzo": k["indirizzo"], "nome": k["nome"], "collegati": n }))
}
pub fn connect(app: &App, b: &Value) -> Res<Value> {
    let mut at = outside::address(b["indirizzo"].as_str().unwrap_or(""))?;
    // the address of the page one looks at is good too
    let p = at.path().split("/web").next().unwrap_or("").trim_end_matches('/').to_string();
    at.set_path(&format!("{p}/"));
    let key = text::trim(b["chiave"].as_str().unwrap_or("")).to_string();
    if key.is_empty() || key.len() > 200 || !key.bytes().all(|b| b.is_ascii_alphanumeric()) { return Err(bad("Chiave non valida: si crea nel pannello di Jellyfin, alla voce Chiavi API.", "chiave")); }
    let who = call(at.as_str(), &key, "System/Info/Public", &[])?;
    let id = who["Id"].as_str().filter(|i| i.len() == 32 && i.bytes().all(|b| b.is_ascii_hexdigit())).ok_or_else(|| bad("A questo indirizzo non risponde un server Jellyfin.", "indirizzo"))?;
    // that page answers to everybody: whether the key is good is known from what needs one
    call(at.as_str(), &key, "Items", &[("Recursive", "true"), ("Limit", "1")])?;
    let k = json!({ "indirizzo": at.as_str(), "chiave": key, "server": id, "nome": Some(said(&who["ServerName"], 100)).filter(|n| !n.is_empty()).unwrap_or("Jellyfin".into()) });
    db::set_setting(&app.db(), HERE, &k.to_string())?;
    state(app)
}
/// The numbers stay with the items: with the server back they are good again.
pub fn forget(app: &App) -> Res<Value> { db::set_setting(&app.db(), HERE, "")?; state(app) }

/// Where an item is seen on the server. Not told on the phones: it is an address of the home.
pub fn page(c: &Connection, id: &Value) -> Res<Option<Value>> {
    let Some(id) = id.as_str().filter(|_| !crate::readers::who().away) else { return Ok(None) };
    let k = kept(c)?;
    let (Some(at), Some(server)) = (k["indirizzo"].as_str(), k["server"].as_str()) else { return Ok(None) };
    Ok(Some(json!({ "schema": "jellyfin", "nome": "Jellyfin", "url": format!("{at}web/#/details?id={id}&serverId={server}") })))
}

struct There { id: String, name: String, year: Option<i64>, kind: &'static str, by: Vec<String>, numbers: Vec<(&'static str, String)> }
fn there(x: &Value) -> Option<There> {
    let (kind, name) = (KINDS.iter().find(|k| x["Type"] == k.0)?.1, said(&x["Name"], 300));
    let id = services::number("jellyfin", x["Id"].as_str()?)?;
    let film = if x["Type"] == "Series" { "tv" } else { "movie" };
    let numbers = x["ProviderIds"].as_object().into_iter().flatten().filter_map(|(k, v)| {
        let (site, v) = match (k.to_lowercase().as_str(), v.as_str()?) {
            ("imdb", v) => ("imdb", v.to_string()), ("tmdb", v) => ("tmdb", format!("{film}/{v}")),
            ("musicbrainzalbum", v) => ("mb_release", v.to_lowercase()), ("musicbrainzreleasegroup", v) => ("mb_gruppo", v.to_lowercase()), _ => return None,
        };
        services::number(site, &v).map(|n| (site, n))
    }).collect();
    let by = std::iter::once(&x["AlbumArtist"]).chain(x["Artists"].as_array().into_iter().flatten()).map(|a| text::fold(&said(a, 200))).filter(|a| !a.is_empty()).collect();
    (!name.is_empty()).then_some(There { id, name, year: x["ProductionYear"].as_i64(), kind, by, numbers })
}

/// What is there and seems to be here, with how sure it is: the same number elsewhere, the same title with its year or its
/// author, or the title alone. Nothing is written.
pub fn matches(app: &App) -> Res<Value> {
    let k = kept(&app.db())?;
    let (Some(at), Some(key)) = (k["indirizzo"].as_str(), k["chiave"].as_str()) else { return Err(Error::new(409, "Il server Jellyfin non è collegato.")) };
    let mut all: Vec<There> = vec![];
    let mut from = 0;
    while from < MOST {
        let kinds = KINDS.map(|k| k.0).join(",");
        let v = call(at, key, "Items", &[("Recursive", "true"), ("IncludeItemTypes", &kinds), ("Fields", "ProviderIds"), ("EnableImages", "false"), ("SortBy", "SortName"), ("StartIndex", &from.to_string()), ("Limit", &PAGE.to_string())])?;
        let l = v["Items"].as_array().map(Vec::as_slice).unwrap_or_default();
        all.extend(l.iter().take(PAGE).filter_map(there));
        from += PAGE;
        if l.len() < PAGE { break; }
    }
    let mut by_number: HashMap<(&str, &str), Vec<usize>> = HashMap::new();
    let mut by_title: HashMap<(&str, String), Vec<usize>> = HashMap::new();
    for (n, x) in all.iter().enumerate() {
        for (s, v) in &x.numbers { by_number.entry((s, v)).or_default().push(n); }
        by_title.entry((x.kind, text::fold(&x.name))).or_default().push(n);
    }
    let c = app.db();
    let mut out = vec![];
    let mut done = 0;
    for b in rows(&c, "SELECT id, titolo, anno_pubblicazione AS anno, tipo_media, (SELECT group_concat(a.nome, char(10)) FROM libri_autori j JOIN autori a ON a.id = j.autore_id WHERE j.libro_id = l.id) AS autori FROM libri l WHERE deleted_at IS NULL AND is_desiderata = 0 AND tipo_media IN ('dvd', 'disco', 'audiolibro') ORDER BY in_ordine(titolo)", &[])? {
        let id = b["id"].as_i64().unwrap_or(0);
        let has = services::numbers(&c, id)?;
        // one already joined to something that is still there is settled
        if let Some(j) = has["jellyfin"].as_str() { if all.iter().any(|x| x.id == j) { done += 1; continue; } }
        let same = has.as_object().into_iter().flatten().filter_map(|(s, v)| by_number.get(&(s.as_str(), v.as_str()?))).flatten().find(|n| b["tipo_media"] == all[**n].kind);
        let authors: Vec<String> = b["autori"].as_str().unwrap_or("").lines().map(text::fold).collect();
        let hit = same.map(|n| (*n, "numero")).or_else(|| {
            let l = by_title.get(&(b["tipo_media"].as_str()?, text::fold(b["titolo"].as_str()?)))?;
            // the year of a record may be that of a reprint: its artist says more
            let sure = |x: &There| x.by.iter().any(|a| authors.contains(a)) || (x.kind == "dvd" && x.year.is_some() && x.year == b["anno"].as_i64());
            let good: Vec<usize> = l.iter().copied().filter(|n| sure(&all[*n])).collect();
            match good[..] { [n] => Some((n, "titolo")), _ => Some((*good.first().or(l.first())?, "dubbio")) }
        });
        if let Some((n, how)) = hit {
            let x = &all[n];
            out.push(json!({ "libro": id, "titolo": b["titolo"], "anno": b["anno"], "tipo_media": b["tipo_media"], "autori": b["autori"].as_str().map(|a| a.replace('\n', ", ")), "la": { "id": x.id, "nome": x.name, "anno": x.year }, "certezza": how }));
        }
    }
    Ok(json!({ "items": out, "sul_server": all.len(), "gia": done }))
}
pub fn link(app: &App, b: &Value) -> Res<Value> {
    let l = b["items"].as_array().map(Vec::as_slice).unwrap_or_default();
    routes::tx(app, |c| {
        for x in l {
            let id = x["libro"].as_i64().unwrap_or(0);
            catalog::get(c, id)?;
            services::save_numbers(c, id, &json!({ "jellyfin": x["id"] }))?;
        }
        Ok(json!({ "collegati": l.len() }))
    })
}
