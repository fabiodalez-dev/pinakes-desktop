//! The account the owner has on Discogs: what a record is worth there, the collection and the wants.
//! Votes and prices are shown and never kept: they are theirs, and they change by the hour.
use crate::{catalog, copies, items, services, text, App, Error, Req, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

const PER: i64 = 100;

fn token(k: &crate::scrape::Keys) -> Res<&str> {
    k.discogs.as_deref().ok_or_else(|| Error::new(422, "Token di Discogs mancante: inseriscilo nelle impostazioni."))
}

/// The record of an item on Discogs: the one written down, or the only one with its barcode.
fn release(app: &App, web: &dyn crate::scrape::Fetch, id: i64, t: &str) -> Res<String> {
    let b = catalog::get(&app.db(), id)?;
    if let Some(n) = b["identificatori"]["discogs_release"].as_str() { return Ok(n.into()); }
    let unknown = || Error::new(404, "Edizione di Discogs non indicata: in Modifica scrivi il suo numero o incolla l'indirizzo della pagina.");
    let q = match (b["ean"].as_str(), b["numero_catalogo"].as_str()) {
        (Some(e), _) => format!("barcode={}", e.trim_start_matches('0')),
        (_, Some(c)) => format!("catno={}", crate::scrape::enc(c)),
        _ => return Err(unknown()),
    };
    let d = items::discogs(web, &format!("/database/search?type=release&per_page=2&{q}"), t).map_err(items::down)?.unwrap_or_default();
    // two editions with the same number: only the owner can say which one is on the shelf
    if d["results"].as_array().is_none_or(|r| r.len() != 1) { return Err(unknown()); }
    let n = d["results"][0]["id"].as_i64().ok_or_else(unknown)?.to_string();
    let c = app.db();
    services::save_numbers(&c, id, &json!({ "discogs_release": n }))?;
    Ok(n)
}

pub fn market(app: &App, web: &dyn crate::scrape::Fetch, k: &crate::scrape::Keys, id: i64) -> Res<Value> {
    let t = token(k)?;
    let n = release(app, web, id, t)?;
    let coin = if k.lingua == "en" { "USD" } else { "EUR" };
    let r = items::discogs(web, &format!("/releases/{n}?curr_abbr={coin}"), t).map_err(items::down)?.ok_or_else(|| Error::new(404, "Discogs non conosce più questa edizione."))?;
    // only who has filled the page of the sellers gets these: without them the rest is still good
    let p = items::discogs(web, &format!("/marketplace/price_suggestions/{n}"), t).ok().flatten().unwrap_or_default();
    const STATES: [&str; 8] = ["Mint (M)", "Near Mint (NM or M-)", "Very Good Plus (VG+)", "Very Good (VG)", "Good Plus (G+)", "Good (G)", "Fair (F)", "Poor (P)"];
    let prices: Vec<Value> = STATES.iter().filter_map(|s| Some(json!({ "stato": s, "prezzo": (p[*s]["value"].as_f64()? * 100.0).round() / 100.0, "valuta": p[*s]["currency"] }))).collect();
    let c = &r["community"];
    Ok(json!({
        "url": format!("https://www.discogs.com/release/{n}"), "voto": c["rating"]["average"].as_f64().filter(|_| c["rating"]["count"].as_i64().unwrap_or(0) > 0), "voti": c["rating"]["count"],
        "possessori": c["have"], "desiderata": c["want"], "in_vendita": r["num_for_sale"], "minimo": r["lowest_price"], "valuta": coin, "prezzi": prices,
    }))
}

fn name(web: &dyn crate::scrape::Fetch, t: &str) -> Res<String> {
    let me = items::discogs(web, "/oauth/identity", t).map_err(items::down)?.unwrap_or_default();
    me["username"].as_str().map(String::from).ok_or_else(|| Error::new(502, "Discogs non dice di chi è questo token."))
}
/// Whose token it is, and how much there is to take.
pub fn account(web: &dyn crate::scrape::Fetch, k: &crate::scrape::Keys) -> Res<Value> {
    let t = token(k)?;
    let who = name(web, t)?;
    let u = items::discogs(web, &format!("/users/{}", crate::scrape::enc(&who)), t).map_err(items::down)?.unwrap_or_default();
    Ok(json!({ "utente": who, "collezione": u["num_collection"].as_i64().unwrap_or(0), "desideri": u["num_wantlist"].as_i64().unwrap_or(0) }))
}

/// The record already here: by its number, else by catalogue number and title.
fn here(c: &Connection, n: &str, b: &Value) -> Res<Option<i64>> {
    let by: Option<i64> = c.query_row("SELECT l.id FROM identificatori i JOIN libri l ON l.id = i.libro_id WHERE i.schema = 'discogs_release' AND i.valore = ? AND l.deleted_at IS NULL ORDER BY l.is_desiderata, l.id LIMIT 1", [n], |r| r.get(0)).optional()?;
    let plain = |s: &str| text::fold(s).chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let (Some(no), Some(title)) = (b["numero_catalogo"].as_str().map(plain).filter(|s| !s.is_empty()), b["titolo"].as_str().map(plain)) else { return Ok(by) };
    if by.is_some() { return Ok(by); }
    // one already tied to another number is another edition
    let all: Vec<(i64, String, String)> = c.prepare_cached("SELECT id, numero_catalogo, titolo FROM libri l WHERE deleted_at IS NULL AND numero_catalogo IS NOT NULL AND NOT EXISTS (SELECT 1 FROM identificatori i WHERE i.libro_id = l.id AND i.schema = 'discogs_release')")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
    Ok(all.into_iter().find(|x| plain(&x.1) == no && plain(&x.2) == title).map(|x| x.0))
}

/// One page of the collection or of the wants. What is already here is only filled where it is empty.
pub fn import(app: &App, web: &dyn crate::scrape::Fetch, k: &crate::scrape::Keys, r: &Req) -> Res<Value> {
    let t = token(k)?;
    let (wants, page) = (r.q("cosa") == "desideri", r.q("pagina").parse::<i64>().unwrap_or(1).max(1));
    let who = if r.q("utente").is_empty() { name(web, t)? } else { r.q("utente").to_string() };
    let u = crate::scrape::enc(&who);
    // in the order of the artist two copies of the same record are one after the other
    let path = if wants { format!("/users/{u}/wants?per_page={PER}&page={page}") } else { format!("/users/{u}/collection/folders/0/releases?sort=artist&sort_order=asc&per_page={PER}&page={page}") };
    let d = items::discogs(web, &path, t).map_err(items::down)?.unwrap_or_default();
    let rows = d[if wants { "wants" } else { "releases" }].as_array().cloned().unwrap_or_default();
    let c = app.db();
    if page == 1 { copies::make(app, &c, "importazione")?; }
    let tx = c.unchecked_transaction()?;
    let (mut new, mut filled, mut same, mut ids, mut wrong) = (0, 0, 0, vec![], vec![]);
    // how many times each record was met, on this page and on the ones before: the caller carries it along
    let body: Value = if r.body.is_empty() { Value::Null } else { r.json()? };
    let mut twice: std::collections::HashMap<String, i64> = body["visti"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_i64()?))).collect();
    for x in &rows {
        let info = &x["basic_information"];
        let Some(mut b) = items::from_discogs(info).map(Value::Object) else { continue };
        let n = info["id"].as_i64().or(x["id"].as_i64()).unwrap_or(0).to_string();
        // the picture and the tracks come later, with the rest of the data
        b.as_object_mut().unwrap().remove("copertina_url");
        b["identificatori"]["discogs_release"] = json!(n);
        if let Some(v) = x["rating"].as_i64().filter(|v| (1..=5).contains(v)) { b["rating"] = json!(v); }
        tx.execute_batch("SAVEPOINT uno")?;
        let done = (|| -> Res<()> {
            match here(&tx, &n, &b)? {
                Some(i) if twice.contains_key(&n) && !wants => {
                    // the same record once more in the same collection is one more copy
                    let of = twice.get_mut(&n).unwrap();
                    *of += 1;
                    let had: i64 = tx.query_row("SELECT copie_totali FROM libri WHERE id = ?", params![i], |r| r.get(0))?;
                    if had < *of { catalog::save(&tx, Some(i), &json!({ "copie_totali": *of }))?; }
                }
                Some(i) => {
                    twice.insert(n.clone(), 1);
                    let old = catalog::get(&tx, i)?;
                    let mut set = json!({});
                    for (k, v) in b.as_object().unwrap() {
                        if k == "identificatori" || k == "extra" {
                            let new = services::missing(&old[k], v);
                            if !new.as_object().unwrap().is_empty() { set[k] = new; }
                            continue;
                        }
                        let empty = match k.as_str() { "tipo_media" => false, k => old[k].is_null() || old[k].as_array().is_some_and(|a| a.is_empty()) };
                        if empty { set[k] = v.clone(); }
                    }
                    // wanted here and in the collection there: it has arrived
                    if !wants && old["is_desiderata"] == 1 { set["is_desiderata"] = json!(0); }
                    if set.as_object().unwrap().is_empty() { same += 1 } else { catalog::save(&tx, Some(i), &set)?; filled += 1; }
                }
                None => {
                    twice.insert(n.clone(), 1);
                    b["is_desiderata"] = json!(wants as i64);
                    ids.push(catalog::save(&tx, None, &b)?);
                    new += 1;
                }
            }
            Ok(())
        })();
        if let Err(e) = done {
            tx.execute_batch("ROLLBACK TO uno")?;
            wrong.push(json!({ "titolo": b["titolo"], "errore": e.msg }));
        }
        tx.execute_batch("RELEASE uno")?;
    }
    tx.commit()?;
    Ok(json!({ "utente": who, "pagina": page, "pagine": d["pagination"]["pages"].as_i64().unwrap_or(1), "totale": d["pagination"]["items"], "letti": rows.len(), "nuovi": new, "completati": filled, "uguali": same, "ids": ids, "errori": wrong, "visti": twice }))
}
