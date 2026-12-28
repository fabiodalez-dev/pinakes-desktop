//! What a Kobo asks of its shop, answered from here: the EPUBs of the library and its collections go on the reader, how
//! far one has read comes back. The addresses and the names are those the reader uses with the shop. Nothing is passed on
//! to the shop, so what was bought there does not arrive while the reader is set on this library.
use crate::{catalog::{self, rows}, digital, doors, home, lang, opds, pictures, reader, App, Error, Reply, Req, Res};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use rusqlite::{params, types::Value as Sql, Connection};
use serde_json::{json, Map, Value};
use std::{collections::HashMap, path::{Path, PathBuf}};

/// Things sent in one answer; the reader comes back for the rest.
const BATCH: usize = 100;
const SHOP: &str = "https://storeapi.kobo.com";

/// The name of a thing for one reader: its number is in it, and nobody makes one up.
fn uuid(who: &str, kind: &str, n: i64) -> String { let h = home::digest(&format!("{who}:{kind}:{n}")); format!("{n:08x}-{}-4{}-a{}-{}", &h[..4], &h[4..7], &h[7..10], &h[10..22]) }
fn number(who: &str, kind: &str, s: &str) -> Res<i64> { s.get(..8).and_then(|h| i64::from_str_radix(h, 16).ok()).filter(|n| uuid(who, kind, *n) == s.to_lowercase()).ok_or_else(home::gone) }
fn utc(s: &Value) -> String { format!("{}Z", s.as_str().filter(|s| s.len() >= 19).and_then(|s| s.get(..19)).unwrap_or("2000-01-01 00:00:00").replace(' ', "T")) }
/// The moment one last read is kept by the clock of this computer.
fn read_at(f: &Value) -> Option<chrono::DateTime<chrono::Utc>> {
    use chrono::TimeZone;
    let t = chrono::NaiveDateTime::parse_from_str(f["letto_il"].as_str()?, "%Y-%m-%d %H:%M:%S").ok()?;
    chrono::Local.from_local_datetime(&t).earliest().map(|t| t.to_utc())
}
fn word(t: chrono::DateTime<chrono::Utc>) -> String { t.format("%Y-%m-%dT%H:%M:%SZ").to_string() }

/// The collections chosen for a reader; none chosen is all of them, and every EPUB.
fn chosen(a: &Value) -> Vec<i64> { a["raccolte"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect() }
fn among(l: &[i64]) -> String { l.iter().map(i64::to_string).collect::<Vec<_>>().join(",") }
/// The EPUBs of a reader, one for each item: (file, item).
fn wanted(c: &Connection, a: &Value) -> Res<Vec<(i64, i64)>> {
    let l = chosen(a);
    // a dynamic collection gives who is in it now
    let ruled: Vec<i64> = crate::collections::dynamic(c)?.into_iter().filter(|x| l.contains(&x.0)).map(|x| crate::collections::members(c, x.0)).collect::<Res<Vec<_>>>()?.concat();
    let only = if l.is_empty() { String::new() } else { format!("AND (l.id IN (SELECT libro_id FROM raccolte_libri WHERE raccolta_id IN ({})) OR l.id IN ({}))", among(&l), among(&ruled)) };
    Ok(c.prepare(&format!("SELECT min(d.id), l.id FROM digitali d JOIN libri l ON l.id = d.libro_id WHERE l.deleted_at IS NULL AND d.formato = 'epub' AND d.protetto = 0 AND d.collegato < 2 {only} GROUP BY l.id ORDER BY 1"))?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?)
}

/// What a reader calls by a name, only when it is among what it takes: the file and its item. The rest is not there, as a book that never was.
fn within(c: &Connection, a: &Value, n: i64) -> Res<(Value, Value)> {
    let (_, book) = wanted(c, a)?.into_iter().find(|x| x.0 == n).ok_or_else(home::gone)?;
    Ok((digital::one(c, n)?, catalog::get(c, book)?))
}
fn named(c: &Connection, a: &Value, id: &str) -> Res<(Value, Value)> { within(c, a, number(a["id"].as_str().unwrap_or(""), "libro", id)?) }

fn entitlement(who: &str, f: &Value, b: &Value, gone: bool) -> Value {
    let id = uuid(who, "libro", f["id"].as_i64().unwrap_or(0));
    json!({ "Accessibility": "Full", "ActivePeriod": { "From": word(chrono::Utc::now()) }, "Created": utc(&b["created_at"]), "CrossRevisionId": id, "Id": id, "IsRemoved": gone, "IsHiddenFromArchive": false, "IsLocked": false,
        "LastModified": utc(&b["updated_at"]), "OriginCategory": "Imported", "RevisionId": id, "Status": "Active" })
}
fn metadata(who: &str, base: &str, f: &Value, b: &Value) -> Value {
    let n = f["id"].as_i64().unwrap_or(0);
    let id = uuid(who, "libro", n);
    let names = |k: &str| b[k].as_array().into_iter().flatten().filter_map(|a| a["nome"].as_str()).collect::<Vec<_>>();
    let writers = opds::writers(b);
    let url = format!("{base}/download/{id}/epub");
    let files = ["EPUB3", "EPUB"].map(|k| json!({ "Format": k, "Size": f["dimensione"], "Url": url, "Platform": "Generic" }));
    let mut m = json!({ "Categories": ["00000000-0000-0000-0000-000000000001"], "Contributors": writers, "ContributorRoles": writers.iter().map(|a| json!({ "Name": a })).collect::<Vec<_>>(),
        "CoverImageId": uuid(who, b["copertina"].as_str().unwrap_or(""), n), "CrossRevisionId": id, "CurrentDisplayPrice": { "CurrencyCode": "USD", "TotalAmount": 0 }, "CurrentLoveDisplayPrice": { "TotalAmount": 0 },
        "Description": b["descrizione"], "DownloadUrls": files, "EntitlementId": id, "ExternalIds": [], "Genre": "00000000-0000-0000-0000-000000000001",
        "IsEligibleForKoboLove": false, "IsInternetArchive": false, "IsPreOrder": false, "IsSocialEnabled": true, "Language": b["lingua"].as_str().and_then(|l| l.split(", ").next()).map(lang::code).filter(|l| l.len() == 2).unwrap_or_else(|| "en".into()),
        "PhoneticPronunciations": {}, "PublicationDate": format!("{:04}-01-01T00:00:00Z", b["anno_pubblicazione"].as_i64().unwrap_or(2000).clamp(1, 9999)), "Publisher": { "Imprint": "", "Name": names("editori").first() }, "RevisionId": id, "Title": b["titolo"], "WorkId": id });
    if let (Some(s), Some(i)) = (b["collana"].as_str(), b["collana_id"].as_i64()) {
        let v = b["numero_serie"].as_str().and_then(|n| n.replace(',', ".").parse::<f64>().ok()).filter(|v| v.is_finite());
        m["Series"] = json!({ "Name": s, "Number": b["numero_serie"].as_str().unwrap_or(""), "NumberFloat": v.unwrap_or(0.0), "Id": uuid(who, "collana", i) });
    }
    m
}
fn status(b: &Value) -> &'static str { match b["stato_lettura"].as_str() { Some("in_lettura") => "Reading", Some("letto") => "Finished", _ => "ReadyToRead" } }
fn percent(f: &Value) -> i64 { (f["fatto"].as_f64().unwrap_or(0.0) * 100.0).round() as i64 }
fn state(who: &str, f: &Value, b: &Value) -> Value {
    let at = read_at(f).map_or_else(|| utc(&b["updated_at"]), word);
    json!({ "EntitlementId": uuid(who, "libro", f["id"].as_i64().unwrap_or(0)), "Created": utc(&b["created_at"]), "LastModified": at, "PriorityTimestamp": at,
        "StatusInfo": { "LastModified": at, "Status": status(b), "TimesStartedReading": i64::from(status(b) != "ReadyToRead") }, "Statistics": { "LastModified": at }, "CurrentBookmark": { "LastModified": at, "ProgressPercent": percent(f) } })
}
fn how_far(f: &Value, b: &Value) -> String { format!("{} {}", status(b), percent(f)) }

/// What each reader was given is written in `consegne`: the print of it, and the turn it went out in. A turn counts as
/// arrived when the reader comes back with its number: what went lost on the way goes out again ('?'). An empty print
/// is a thing taken off, '-' one that was deleted on the reader and is not given back by itself.
fn sync(c: &Connection, a: &Value, base: &str, token: &str) -> Res<(Value, String)> {
    let who = a["id"].as_str().unwrap_or("");
    let turn = B64.decode(token).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v["pinakes"].as_i64());
    match turn {
        // a reader that begins again has nothing
        None => { forget(c, who)?; }
        Some(t) => {
            c.execute("DELETE FROM consegne WHERE accesso = ? AND impronta = '' AND giro <= ?", params![who, t])?;
            c.execute("UPDATE consegne SET impronta = '?' WHERE accesso = ? AND giro > ? AND impronta NOT IN ('', '-')", params![who, t])?;
        }
    }
    let now = turn.unwrap_or(0).max(c.query_row("SELECT coalesce(max(giro), 0) FROM consegne WHERE accesso = ?", [who], |r| r.get(0))?) + 1;
    let mut had: HashMap<(String, i64), String> = c.prepare("SELECT voce, numero, impronta FROM consegne WHERE accesso = ?")?.query_map([who], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))?.collect::<Result<_, _>>()?;
    let put = |kind: &str, n: i64, print: &str| c.execute("INSERT OR REPLACE INTO consegne (accesso, voce, numero, impronta, giro) VALUES (?, ?, ?, ?, ?)", params![who, kind, n, print, now]);
    let mut out: Vec<Value> = vec![];
    let mut there = HashMap::new();
    let mut whole = true;
    for (n, book) in wanted(c, a)? {
        if out.len() >= BATCH { whole = false; break; }
        let old = had.remove(&("libro".into(), n));
        if old.as_deref() == Some("-") { continue; }
        let (f, b) = (digital::one(c, n)?, catalog::get(c, book)?);
        let m = metadata(who, "", &f, &b);
        // the numbers of the shop do not change a book: what it is, and the file
        let print = home::digest(&format!("{m}{}", f["impronta"]));
        let (far, known) = (how_far(&f, &b), had.remove(&("stato".into(), n)));
        let fresh = old.as_deref().is_none_or(|o| o.is_empty() || o == "?");
        if old.as_deref() != Some(&print) {
            // a linked file that is not there now is not promised
            if digital::told(f.clone())["manca"] == true { continue; }
            let mut e = json!({ "BookEntitlement": entitlement(who, &f, &b, false), "BookMetadata": metadata(who, base, &f, &b) });
            if fresh { e["ReadingState"] = state(who, &f, &b); put("stato", n, &far)?; }
            out.push(if fresh { json!({ "NewEntitlement": e }) } else { json!({ "ChangedEntitlement": e }) });
            put("libro", n, &print)?;
        }
        if !fresh && known.as_deref() != Some(&far) { out.push(json!({ "ChangedReadingState": { "ReadingState": state(who, &f, &b) } })); put("stato", n, &far)?; }
        there.insert(book, n);
    }
    if whole {
        for ((kind, n), print) in had.iter().filter(|x| x.0.0 != "lista") {
            if out.len() >= BATCH { whole = false; break; }
            if kind == "stato" || print == "-" { c.execute("DELETE FROM consegne WHERE accesso = ? AND voce = ? AND numero = ?", params![who, kind, n])?; continue; }
            let (f, b) = (json!({ "id": n }), json!({ "titolo": "" }));
            out.push(json!({ "ChangedEntitlement": { "BookEntitlement": entitlement(who, &f, &b, true), "BookMetadata": metadata(who, base, &f, &b) } }));
            put("libro", *n, "")?;
        }
    }
    if whole {
        let l = chosen(a);
        for r in rows(c, &format!("SELECT id, nome, created_at FROM raccolte {} ORDER BY ordine, id", if l.is_empty() { String::new() } else { format!("WHERE id IN ({})", among(&l)) }), &[])? {
            let n = r["id"].as_i64().unwrap_or(0);
            let mut inside: Vec<i64> = c.prepare_cached("SELECT libro_id FROM raccolte_libri WHERE raccolta_id = ? ORDER BY ordine, libro_id")?.query_map([n], |r| r.get(0))?.collect::<Result<_, _>>()?;
            if inside.is_empty() { inside = crate::collections::members(c, n)?; }
            let items: Vec<Value> = inside.iter().filter_map(|b| there.get(b)).map(|f| json!({ "RevisionId": uuid(who, "libro", *f), "Type": "ProductRevisionTagItem" })).collect();
            // one with nothing for a reader stays here
            if items.is_empty() { continue; }
            if out.len() >= BATCH { whole = false; break; }
            let (id, print, old) = (uuid(who, "lista", n), home::digest(&format!("{}{items:?}", r["nome"])), had.remove(&("lista".into(), n)));
            if old.as_deref() == Some(&print) { continue; }
            let tag = json!({ "Tag": { "Created": utc(&r["created_at"]), "Id": id, "Items": items, "LastModified": word(chrono::Utc::now()), "Name": r["nome"], "Type": "UserTag" } });
            out.push(if old.as_deref().is_none_or(|o| o.is_empty() || o == "?") { json!({ "NewTag": tag }) } else { json!({ "ChangedTag": tag }) });
            put("lista", n, &print)?;
        }
        if whole {
            for (_, n) in had.keys().filter(|x| x.0 == "lista") {
                if out.len() >= BATCH { whole = false; break; }
                out.push(json!({ "DeletedTag": { "Tag": { "Id": uuid(who, "lista", *n), "LastModified": word(chrono::Utc::now()) } } }));
                put("lista", *n, "")?;
            }
        }
    }
    let head = format!("x-kobo-synctoken: {}\r\n{}", B64.encode(json!({ "pinakes": if out.is_empty() { turn.unwrap_or(0) } else { now } }).to_string()), if whole { "" } else { "x-kobo-sync: continue\r\n" });
    Ok((json!(out), head))
}
/// Everything goes out again the next time.
pub fn forget(c: &Connection, who: &str) -> Res<()> { c.execute("DELETE FROM consegne WHERE accesso = ?", [who])?; Ok(()) }

/// How far one is on the reader. What was read here after that is newer, and goes back instead.
fn arrived(app: &App, a: &Value, id: &str, b: &Value) -> Res<Value> {
    let who = a["id"].as_str().unwrap_or("");
    let f = named(&app.db(), a, id)?.0;
    let n = f["id"].as_i64().unwrap_or(0);
    let s = &b["ReadingStates"][0];
    let (mark, info) = (&s["CurrentBookmark"], s["StatusInfo"]["Status"].as_str().unwrap_or(""));
    let when = ["/LastModified", "/CurrentBookmark/LastModified", "/StatusInfo/LastModified"].iter().filter_map(|k| s.pointer(k)?.as_str()?.parse::<chrono::DateTime<chrono::Utc>>().ok()).max();
    let part = mark["ProgressPercent"].as_f64().filter(|p| p.is_finite()).map(|p| (p / 100.0).clamp(0.0, 1.0));
    // the clock of this computer keeps whole seconds
    let newer = read_at(&f).is_none_or(|t| when.is_some_and(|w| w >= t));
    if newer && ["Reading", "Finished"].contains(&info) {
        let place = mark["Location"]["Source"].as_str().filter(|s| s.len() < 2000).and_then(|src| reader::place(app, &f, src, mark["ContentSourceProgressPercent"].as_f64().unwrap_or(0.0) / 100.0));
        let mut c = app.db();
        let t = c.transaction()?;
        let f = digital::one(&t, n)?;
        // a time to come is a wrong clock
        let at = when.unwrap_or_else(chrono::Utc::now).min(chrono::Utc::now()).with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S").to_string();
        reader::reported(&t, &f, part.or(f["fatto"].as_f64()).unwrap_or(0.0), info == "Finished", place, &at)?;
        let (f, b) = (digital::one(&t, n)?, catalog::get(&t, f["libro_id"].as_i64().unwrap_or(0))?);
        // the reader knows already
        t.execute("UPDATE consegne SET impronta = ? WHERE accesso = ? AND voce = 'stato' AND numero = ? AND impronta <> '?'", params![how_far(&f, &b), who, n])?;
        t.commit()?;
    } else if !newer { app.db().execute("UPDATE consegne SET impronta = '' WHERE accesso = ? AND voce = 'stato' AND numero = ?", params![who, n])?; }
    let good = json!({ "Result": "Success" });
    let t = word(chrono::Utc::now());
    Ok(json!({ "RequestResult": "Success", "UpdateResults": [{ "EntitlementId": id, "CurrentBookmarkResult": good, "StatisticsResult": good, "StatusInfoResult": good, "LastModified": t, "PriorityTimestamp": t }] }))
}

/// Where the reader finds things: everything it needs is here, nothing leads to the shop.
fn resources(base: &str) -> Value {
    let mut m = Map::new();
    for (k, p) in [("add_entitlement", "library/{RevisionIds}"), ("configuration_data", "configuration"), ("delete_entitlement", "library/{Ids}"), ("delete_tag", "library/tags/{TagId}"), ("delete_tag_items", "library/tags/{TagId}/items/delete"), ("device_auth", "auth/device"),
        ("device_refresh", "auth/refresh"), ("get_tests_request", "analytics/gettests"), ("library_book", "user/library/books/{LibraryItemId}"), ("library_items", "user/library"), ("library_metadata", "library/{Ids}/metadata"), ("library_sync", "library/sync"),
        ("post_analytics_event", "analytics/event"), ("reading_state", "library/{Ids}/state"), ("rename_tag", "library/tags/{TagId}"), ("tag_items", "library/tags/{TagId}/Items"), ("tags", "library/tags"), ("user_loyalty_benefits", "user/loyalty/benefits"),
        ("user_platform", "user/platform"), ("user_profile", "user/profile"), ("user_recommendations", "user/recommendations"), ("user_wishlist", "user/wishlist"), ("assets", "assets"), ("products", "products"), ("deals", "deals"), ("affiliaterequest", "affiliate")] { m.insert(k.into(), json!(format!("{base}/v1/{p}"))); }
    m.insert("image_host".into(), json!(base));
    m.insert("image_url_template".into(), json!(format!("{base}/image/{{ImageId}}/{{Width}}/{{Height}}/false/image.jpg")));
    m.insert("image_url_quality_template".into(), json!(format!("{base}/image/{{ImageId}}/{{Width}}/{{Height}}/{{Quality}}/{{IsGreyscale}}/image.jpg")));
    for k in ["kobo_audiobooks_enabled", "kobo_nativeborrow_enabled", "kobo_onestorelibrary_enabled", "kobo_redeem_enabled", "kobo_shelfie_enabled", "kobo_subscriptions_enabled", "kobo_superpoints_enabled", "kobo_wishlist_enabled"] { m.insert(k.into(), json!("False")); }
    json!({ "Resources": m })
}
fn cover(app: &App, a: &Value, id: &str, tall: u32) -> Res<Reply> {
    let n = id.get(..8).and_then(|h| i64::from_str_radix(h, 16).ok()).ok_or_else(home::gone)?;
    let name = { within(&app.db(), a, n)?.1["copertina"].as_str().map(String::from).ok_or_else(home::gone)? };
    if uuid(a["id"].as_str().unwrap_or(""), &name, n) != id.to_lowercase() || !crate::exchange::safe_name(&name) { return Err(home::gone()); }
    let small = if tall <= 500 { pictures::small(app, &name) } else { None };
    let bytes = match small { Some(b) => b, None => std::fs::read(app.dir.join("copertine").join(&name)).ok().and_then(|b| pictures::as_kind(&b, false)).ok_or_else(home::gone)? };
    Ok(Reply::File { name: String::new(), mime: "image/jpeg".into(), bytes })
}

/// `at`: this address as the reader called it, up to its key. What is not known is answered with nothing, as the shop would to who has bought nothing.
pub fn route(app: &App, a: &Value, at: &str, p: &[&str], r: &Req, token: &str) -> Res<(Reply, String)> {
    let who = a["id"].as_str().unwrap_or("");
    let ok = |v: Value| Ok((Reply::Json(200, v), String::new()));
    match (r.method.as_str(), p) {
        ("GET", ["v1", "initialization"]) => Ok((Reply::Json(200, resources(at)), "x-kobo-apitoken: e30=\r\n".into())),
        ("POST", ["v1", "auth", "device" | "refresh"]) => {
            let word = || home::random::<24>().map(|b| B64.encode(b));
            let id = home::hex(&home::random::<16>()?);
            ok(json!({ "AccessToken": word()?, "RefreshToken": word()?, "TokenType": "Bearer", "TrackingId": format!("{}-{}-4{}-a{}-{}", &id[..8], &id[8..12], &id[13..16], &id[17..20], &id[20..]), "UserKey": r.json()?["UserKey"].as_str().unwrap_or("") }))
        }
        ("GET", ["v1", "library", "sync"]) => { let mut c = app.db(); let t = c.transaction()?; let (v, head) = sync(&t, a, at, token)?; t.commit()?; Ok((Reply::Json(200, v), head)) }
        ("GET", ["v1", "library", id, "metadata"]) => { let (f, b) = named(&app.db(), a, id)?; ok(json!([metadata(who, at, &f, &b)])) }
        ("GET", ["v1", "library", id, "state"]) => { let (f, b) = named(&app.db(), a, id)?; ok(json!([state(who, &f, &b)])) }
        ("PUT", ["v1", "library", id, "state"]) => ok(arrived(app, a, id, &r.json()?)?),
        // a list made on the reader stays there: it is told a name for it, and no more
        ("POST", ["v1", "library", "tags"]) => { let id = home::hex(&home::random::<16>()?); Ok((Reply::Json(201, json!(format!("{}-{}-4{}-a{}-{}", &id[..8], &id[8..12], &id[13..16], &id[17..20], &id[20..]))), String::new())) }
        ("DELETE", ["v1", "library", id]) => { app.db().execute("UPDATE consegne SET impronta = '-', giro = 0 WHERE accesso = ? AND voce = 'libro' AND numero = ?", params![who, number(who, "libro", id)?])?; ok(json!({})) }
        ("GET", ["download", id, "epub"]) => { let n = named(&app.db(), a, id)?.0["id"].as_i64().unwrap_or(0); Ok((opds::give(app, n)?, String::new())) }
        ("GET", ["image", id, _, tall, .., "image.jpg"]) => Ok((cover(app, a, id, tall.parse().unwrap_or(0))?, String::new())),
        ("GET" | "POST", ["v1", "analytics", "gettests"]) => ok(json!({ "Result": "Success", "TestKey": "", "Tests": {} })),
        ("GET", ["v1", "user", "loyalty", "benefits"]) => ok(json!({ "Benefits": {} })),
        (_, [] | ["v1", ..]) => ok(json!({})),
        _ => Err(home::gone()),
    }
}

// ---- the setting on the reader, with a cable -----------------------------------------

fn setting(root: &Path) -> Option<PathBuf> { let root = crate::digital::real(root).ok()?; crate::digital::real(&root.join(".kobo/Kobo/Kobo eReader.conf")).ok().filter(|p| p.starts_with(&root) && p.is_file()) }
fn written(p: &Path) -> Res<String> {
    let bad = || Error::new(422, "Il file di configurazione del Kobo non è leggibile.");
    if std::fs::metadata(p)?.len() > 4 << 20 { return Err(bad()); }
    String::from_utf8(std::fs::read(p)?).map_err(|_| bad())
}
/// The address a line of the file sets, whatever the section says around it.
fn address(l: &str) -> Option<&str> { l.split_once('=').filter(|x| x.0.trim() == "api_endpoint").map(|x| x.1.trim()) }
/// Whether a connected Kobo asks this program, or one like it, instead of the shop.
pub fn set_here(root: &Path) -> bool { setting(root).and_then(|p| written(&p).ok()).is_some_and(|s| s.lines().filter_map(address).any(|a| a.contains("/kobo/"))) }
/// Writes one line, and leaves the rest as it is. The file as it was stays beside it, the first time.
pub fn set(root: &Path, to: Option<&str>) -> Res<()> {
    let p = setting(root).ok_or_else(|| Error::new(409, "Il file di configurazione del Kobo non è presente: completa prima la configurazione iniziale del lettore."))?;
    let old = written(&p)?;
    let kept = p.with_file_name("Kobo eReader.conf.pinakes");
    // a link by that name is not a copy of ours: it is neither read nor written through
    let ours = || std::fs::symlink_metadata(&kept).is_ok_and(|m| m.is_file());
    if !ours() { std::io::Write::write_all(&mut crate::anew(&kept)?, old.as_bytes())?; }
    let before = || written(&kept).ok().and_then(|s| s.lines().filter_map(address).find(|a| !a.contains("/kobo/")).map(String::from)).unwrap_or_else(|| SHOP.into());
    let line = format!("api_endpoint={}", to.map_or_else(before, String::from));
    let end = if old.contains("\r\n") { "\r\n" } else { "\n" };
    let mut l: Vec<&str> = old.lines().filter(|l| address(l).is_none()).collect();
    match l.iter().position(|l| l.trim() == "[OneStoreServices]") { Some(i) => l.insert(i + 1, &line), None => l.extend(["[OneStoreServices]", &line]) }
    let part = p.with_file_name(format!(".pinakes-{}.parte", home::hex(&home::random::<8>()?)));
    let done = (|| { let mut f = crate::anew(&part)?; std::io::Write::write_all(&mut f, (l.join(end) + end).as_bytes())?; f.sync_all()?; std::fs::rename(&part, &p) })();
    if done.is_err() { let _ = std::fs::remove_file(&part); }
    done.map_err(|e| Error::new(507, "Copia sul lettore non riuscita: verifica che sia collegato e che ci sia spazio.").with(json!({ "detail": e.to_string() })))
}
/// The addresses to write on a reader with this key.
pub fn addresses(app: &App, key: &str) -> Vec<String> { home::roots(app).iter().map(|r| format!("{r}{}{key}", doors::KOBO)).collect() }
pub fn exists(c: &Connection, l: &[i64]) -> Res<bool> { Ok(rows(c, &format!("SELECT id FROM raccolte WHERE id IN ({})", among(l)), &[] as &[Sql])?.len() == l.len()) }
