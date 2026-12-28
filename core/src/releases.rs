//! What is new from the authors and the series one follows.
//!
//! To follow is to say that the catalogues may be asked: without somebody followed nothing here goes on the network.
//! Of an author Open Library is asked for the works by newest first, and Google Books for the newest editions when the
//! person has a key of their own (without one it refuses most questions). Open Library knows the year a work first
//! came out, and of one edition a date written as its cataloguer liked; Google Books a day, a month or a year. Of a
//! series the index of its page is read again (Wikidata, Open Library): what it did not have before is new. Neither
//! says that it knows everything, and both may be months late: the page says which were asked, and when.
use crate::{catalog::{self, rows}, db, lang, routes, scrape::{enc, get_json, Fetch}, series_index, services, works, App, Error, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;

/// The choice of asking by itself: on unless it says "0", as for the indexes of the series.
pub const AUTO: &str = "novita_automatiche";
/// Days between two questions about the same author or series, when the program asks by itself.
const EVERY: i64 = 7;
/// How many are asked at one call: the window never waits for more.
const FEW: usize = 3;

/// A novelty is not shown once its work is in the library, unless it is there as the wish made of it. One that was
/// ignored stays in the list, said as such, so that it can be brought back: it is never counted.
const SHOWN: &str = "NOT EXISTS (SELECT 1 FROM libri l WHERE l.opera = n.opera AND l.deleted_at IS NULL AND (l.is_desiderata = 0 OR l.id IS NOT n.libro_id))";
/// A wish thrown away leaves its novelty new again.
const STATE: &str = "CASE WHEN n.stato = 'desiderata' AND NOT EXISTS (SELECT 1 FROM libri w WHERE w.id = n.libro_id AND w.deleted_at IS NULL) THEN 'nuova' ELSE n.stato END";
const FOLLOWED: &str = "SELECT o.id, CASE WHEN o.autore_id IS NULL THEN 'collana' ELSE 'autore' END AS tipo, o.autore_id, o.collana_id, coalesce(a.nome, s.nome) AS nome, a.pseudonimo, a.chiave, o.dal, o.lingue, o.controllato_il, o.esito, o.noti
    FROM osservati o LEFT JOIN autori a ON a.id = o.autore_id LEFT JOIN collane s ON s.id = o.collana_id";

struct Found { title: String, authors: Vec<String>, date: Option<String>, isbn: Option<String>, number: Option<String>, language: Option<String>, source: &'static str, link: Option<String>, work: Option<String> }
/// What one catalogue said: its name and how it went.
fn source(name: &str, state: &str) -> Value { json!({ "nome": name, "stato": state }) }

/// A date as a catalogue writes it, as far as it can be trusted: the day when it is written in one way only, else the
/// month, else the year. "13/10/2026" is a day for some and a month for others: only its year is taken.
pub fn when(s: &str) -> Option<String> {
    let s = s.trim();
    let day = |f: &str| chrono::NaiveDate::parse_from_str(s, f).ok().map(|d| d.to_string());
    if let Some(d) = day("%Y-%m-%d").or_else(|| day("%B %d, %Y")).or_else(|| day("%b %d, %Y")) { return Some(d); }
    if re!(r"^\d{4}-(?:0[1-9]|1[0-2])$").is_match(s) { return Some(s.into()); }
    re!(r"\b(?:1[5-9]|20)\d\d\b").find(s).map(|m| m.as_str().to_string())
}

/// The languages one reads an author in: those chosen, else those of the items one has, else the one of the program.
fn languages(c: &Connection, f: &Value) -> Res<Vec<String>> {
    let split = |s: &str| lang::normalize(s).split(", ").filter(|l| !l.is_empty()).map(String::from).collect::<Vec<_>>();
    if let Some(l) = f["lingue"].as_str().map(split).filter(|l| !l.is_empty()) { return Ok(l); }
    let mut out: Vec<String> = vec![];
    for x in rows(c, "SELECT l.lingua FROM libri l JOIN libri_autori j ON j.libro_id = l.id WHERE j.autore_id = ? AND l.deleted_at IS NULL AND l.is_desiderata = 0 AND l.lingua IS NOT NULL GROUP BY l.lingua ORDER BY count(*) DESC, l.lingua", &[f["autore_id"].as_i64().into()])? {
        for l in split(x["lingua"].as_str().unwrap_or("")) { if !out.contains(&l) { out.push(l); } }
    }
    if out.is_empty() { out.extend(lang::native(&db::setting(c, "lingua")?.unwrap_or_default()).map(String::from)); }
    Ok(out)
}

/// A followed author or series as the page shows it.
fn shown(c: &Connection, mut f: Value) -> Res<Value> {
    let id = f["id"].as_i64();
    f["lingue_scelte"] = json!(f["lingue"].as_str().is_some_and(|l| !l.is_empty()));
    f["lingue"] = if f["tipo"] == "autore" { json!(languages(c, &f)?) } else { json!([]) };
    f["esito"] = f["esito"].as_str().and_then(|e| serde_json::from_str(e).ok()).unwrap_or(Value::Null);
    // the newest first; what has no date, as the volumes of a series, by its number
    let found = rows(c, &format!("SELECT n.id, n.titolo, n.autori, n.data, n.isbn, n.numero, n.lingua, n.fonte, n.indirizzo, {STATE} AS stato, n.libro_id FROM novita n WHERE n.osservato_id = ? AND {SHOWN} ORDER BY n.data IS NULL, n.data DESC, CAST(n.numero AS INTEGER), n.titolo, n.id"), &[id.into()])?;
    f["nuove"] = json!(found.iter().filter(|n| n["stato"] == "nuova").count());
    f["novita"] = json!(found);
    for k in ["pseudonimo", "chiave", "noti"] { f.as_object_mut().map(|o| o.remove(k)); }
    Ok(f)
}
fn one(c: &Connection, id: i64) -> Res<Value> {
    rows(c, &format!("{FOLLOWED} WHERE o.id = ?"), &[id.into()])?.into_iter().next().ok_or_else(|| Error::new(404, "Elemento non trovato."))
}

/// The page: who is followed, in order of name, each with what was found.
pub fn list(c: &Connection) -> Res<Value> {
    let all = rows(c, &format!("{FOLLOWED} ORDER BY in_ordine(coalesce(a.nome, s.nome)), o.id"), &[])?.into_iter().map(|f| shown(c, f)).collect::<Res<Vec<_>>>()?;
    Ok(json!({ "automatico": db::setting(c, AUTO)?.as_deref() != Some("0"), "nuove": all.iter().filter_map(|f| f["nuove"].as_i64()).sum::<i64>(), "seguiti": all }))
}
/// How many are new: the number the first page and the notices say, the one the page lists.
pub fn count(c: &Connection) -> Res<Value> {
    Ok(json!({ "nuove": c.query_row(&format!("SELECT count(*) FROM novita n WHERE {STATE} = 'nuova' AND {SHOWN}"), [], |r| r.get::<_, i64>(0))?, "seguiti": c.query_row("SELECT count(*) FROM osservati", [], |r| r.get::<_, i64>(0))? }))
}
/// The followed ones that have something new, for the notices: the day is the one the last of it was found, and
/// nothing found after `today` is said, for the clock is the one given.
pub(crate) fn fresh(c: &Connection, today: &str) -> Res<Vec<Value>> {
    rows(c, &format!("SELECT o.id, coalesce(a.nome, s.nome) AS nome, count(*) AS n, max(date(n.trovata_il, 'localtime')) AS giorno FROM novita n JOIN osservati o ON o.id = n.osservato_id LEFT JOIN autori a ON a.id = o.autore_id LEFT JOIN collane s ON s.id = o.collana_id
        WHERE {STATE} = 'nuova' AND {SHOWN} AND date(n.trovata_il, 'localtime') <= ?1 GROUP BY o.id ORDER BY giorno, o.id"), &[today.to_string().into()])
}
/// Whether an author or a series is followed, for the button on its page.
pub fn following(c: &Connection, author: Option<i64>, series: Option<i64>) -> Res<Value> {
    let id: Option<i64> = c.query_row("SELECT id FROM osservati WHERE autore_id IS ?1 AND collana_id IS ?2 AND (?1 IS NOT NULL OR ?2 IS NOT NULL)", params![author, series.filter(|_| author.is_none())], |r| r.get(0)).optional()?;
    let new: i64 = c.query_row(&format!("SELECT count(*) FROM novita n WHERE n.osservato_id IS ? AND {STATE} = 'nuova' AND {SHOWN}"), [id], |r| r.get(0))?;
    Ok(json!({ "id": id, "nuove": new }))
}

fn tongues(b: &Value) -> Option<String> { b["lingue"].as_str().map(lang::normalize).filter(|l| !l.is_empty()) }
/// «Segui»: an author or a series, from today or from the day given. Asked twice, it is followed once.
pub fn follow(c: &Connection, b: &Value) -> Res<Value> {
    let (a, s) = (b["autore_id"].as_i64(), b["collana_id"].as_i64());
    let kind = match (a, s) { (Some(_), None) => "authors", (None, Some(_)) => "series", _ => return Err(Error::new(422, "Dati non validi.")) };
    catalog::entity_get(c, kind, a.or(s).unwrap_or(0))?;
    let since = match b["dal"].as_str() { Some(d) => Some(chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").map_err(|_| Error::new(422, "La data non è valida."))?.to_string()), None => None };
    if let Some(id) = following(c, a, s)?["id"].as_i64() { return shown(c, one(c, id)?); }
    c.execute("INSERT INTO main.osservati (autore_id, collana_id, dal, lingue) VALUES (?, ?, coalesce(?, date('now', 'localtime')), ?)", params![a, s, since, tongues(b)])?;
    shown(c, one(c, c.last_insert_rowid())?)
}
/// The languages one wants of an author, in place of those of the items one has; none given, those again.
pub fn change(c: &Connection, id: i64, b: &Value) -> Res<Value> {
    one(c, id)?;
    c.execute("UPDATE main.osservati SET lingue = ? WHERE id = ?", params![tongues(b), id])?;
    shown(c, one(c, id)?)
}
/// «Non seguire più»: what was found goes with it. The answer is what `follow` takes to follow again as before.
pub fn unfollow(c: &Connection, id: i64) -> Res<Value> {
    let was = rows(c, "SELECT autore_id, collana_id, dal, lingue FROM osservati WHERE id = ?", &[id.into()])?.into_iter().next().ok_or_else(|| Error::new(404, "Elemento non trovato."))?;
    c.execute("DELETE FROM main.osservati WHERE id = ?", [id])?;
    Ok(was)
}
/// «Già visto», «Ignora», and back.
pub fn set(c: &Connection, id: i64, b: &Value) -> Res<Value> {
    let to = b["stato"].as_str().filter(|s| ["nuova", "vista", "ignorata"].contains(s)).ok_or_else(|| Error::new(422, "Dati non validi."))?;
    if c.execute("UPDATE main.novita SET stato = ? WHERE id = ?", params![to, id])? == 0 { return Err(Error::new(404, "Elemento non trovato.")); }
    Ok(json!({ "id": id, "stato": to }))
}
/// «Aggiungi ai desideri»: a wish with what the catalogue said. `isbn` tells that the catalogues can complete it by its code.
pub fn wish(c: &Connection, id: i64) -> Res<Value> {
    let n = rows(c, "SELECT n.*, o.collana_id FROM novita n JOIN osservati o ON o.id = n.osservato_id WHERE n.id = ?", &[id.into()])?.into_iter().next().ok_or_else(|| Error::new(404, "Elemento non trovato."))?;
    let has = !n["isbn"].is_null();
    if let Some(b) = n["libro_id"].as_i64().filter(|b| catalog::get(c, *b).is_ok()) { return Ok(json!({ "libro": b, "isbn": has })); }
    let mut b = json!({ "titolo": n["titolo"], "is_desiderata": 1, "tipo_media": "libro", "isbn13": n["isbn"], "lingua": n["lingua"],
        "autori": n["autori"].as_str().unwrap_or("").split("; ").filter(|a| !a.is_empty()).map(|a| json!({ "nome": a })).collect::<Vec<_>>() });
    if let Some(y) = n["data"].as_str().and_then(|d| d.get(..4)?.parse::<i64>().ok()) { b["anno_pubblicazione"] = json!(y); }
    if !n["collana_id"].is_null() { b["collana_id"] = n["collana_id"].clone(); b["numero_serie"] = n["numero"].clone(); }
    let book = catalog::save(c, None, &b)?;
    c.execute("UPDATE main.novita SET stato = 'desiderata', libro_id = ? WHERE id = ?", params![book, id])?;
    Ok(json!({ "libro": book, "isbn": has }))
}

// ---- asking ---------------------------------------------------------------------

/// The works of an author on Open Library, newest first, each with the edition it has in the first language asked.
fn open_library(web: &dyn Fetch, f: &Value, langs: &[String], out: &mut Vec<Found>) -> Result<(), String> {
    let url = format!("https://openlibrary.org/search.json?q={}&sort=new&lang={}&limit=50&fields=key,title,author_name,first_publish_year,language,editions,editions.key,editions.title,editions.language,editions.publish_date,editions.isbn",
        enc(&format!("author:\"{}\"", f["nome"].as_str().unwrap_or("").replace(['"', '\\'], " "))), enc(&lang::code(langs.first().map_or("", |l| l))));
    let d = get_json(web, &url, None)?.unwrap_or_default();
    let read = |v: &Value| v.as_array().into_iter().flatten().filter_map(Value::as_str).map(lang::normalize).find(|l| langs.contains(l));
    for x in d["docs"].as_array().into_iter().flatten() {
        let (ed, year) = (&x["editions"]["docs"][0], x["first_publish_year"].as_i64().map(|y| y.to_string()));
        // the edition in a language one reads says its own title, day and code; else the work, if it has one such edition, says its year
        let (title, date, isbn, language) = if let Some(l) = read(&ed["language"]) {
            (ed["title"].as_str().or(x["title"].as_str()), ed["publish_date"][0].as_str().and_then(when).or(year), ed["isbn"].as_array().into_iter().flatten().filter_map(Value::as_str).find(|i| i.len() == 13).map(String::from), l)
        } else if let Some(l) = read(&x["language"]) { (x["title"].as_str(), year, None, l) } else { continue };
        let Some(title) = title.filter(|t| !t.is_empty()) else { continue };
        let key = x["key"].as_str().unwrap_or("").trim_start_matches("/works/");
        let known = re!(r"^OL\d+W$").is_match(key);
        out.push(Found { title: title.into(), authors: x["author_name"].as_array().into_iter().flatten().filter_map(|a| a.as_str().map(String::from)).collect(), date, isbn, number: None, language: Some(language),
            source: "Open Library", link: known.then(|| format!("https://openlibrary.org/works/{key}")), work: known.then(|| key.to_string()) });
    }
    Ok(())
}
/// The newest editions of an author on Google Books, in each of the first two languages.
fn google(web: &dyn Fetch, f: &Value, langs: &[String], key: &str, out: &mut Vec<Found>) -> Result<(), String> {
    for l in langs.iter().take(2) {
        let url = format!("https://www.googleapis.com/books/v1/volumes?q={}&orderBy=newest&langRestrict={}&printType=books&maxResults=40", enc(&format!("inauthor:\"{}\"", f["nome"].as_str().unwrap_or("").replace(['"', '\\'], " "))), enc(&lang::code(l)));
        let d = get_json(web, &url, Some(("X-Goog-Api-Key", key)))?.unwrap_or_default();
        for x in d["items"].as_array().into_iter().flatten() {
            let i = &x["volumeInfo"];
            let Some(title) = i["title"].as_str().filter(|t| !t.is_empty()) else { continue };
            if i["language"].as_str().map(lang::normalize).as_ref() != Some(l) { continue; }
            out.push(Found { title: title.into(), authors: i["authors"].as_array().into_iter().flatten().filter_map(|a| a.as_str().map(String::from)).collect(), date: i["publishedDate"].as_str().and_then(when),
                isbn: i["industryIdentifiers"].as_array().into_iter().flatten().find(|n| n["type"] == "ISBN_13").and_then(|n| n["identifier"].as_str()).map(String::from), number: None, language: Some(l.clone()), source: "Google Books",
                link: i["canonicalVolumeLink"].as_str().filter(|u| u.starts_with("https://books.google.") || u.starts_with("https://play.google.com/")).map(String::from), work: None });
        }
    }
    Ok(())
}

/// Asks about one followed author or series and writes down what is new. The library is not held while the network answers.
fn ask(app: &App, f: &Value) -> Res<i64> {
    let id = f["id"].as_i64().unwrap_or(0);
    let (off, key, langs) = { let c = app.db(); (db::setting(&c, services::OFF)?.unwrap_or_default(), db::setting(&c, "google_key")?.filter(|k| !k.is_empty()), if f["tipo"] == "autore" { languages(&c, f)? } else { vec![] }) };
    let (mut found, mut sources, mut numbers): (Vec<Found>, Vec<Value>, Option<BTreeSet<i64>>) = (vec![], vec![], None);
    if f["tipo"] == "autore" {
        let web = routes::web(app)?;
        let mut went = |name: &str, r: Option<Result<(), String>>, missing: &str| sources.push(source(name, match &r { None => missing, Some(Ok(())) => "ok", Some(Err(_)) => "errore" }));
        went("Open Library", (!services::is_off(&off, "openlibrary")).then(|| open_library(&*web, f, &langs, &mut found)), "spenta");
        let on = !services::is_off(&off, "google");
        went("Google Books", key.as_deref().filter(|_| on).map(|k| google(&*web, f, &langs, k, &mut found)), if on { "senza_chiave" } else { "spenta" });
    } else {
        // the index of the series, as its page asks for it: the one already chosen there, else the one that leaves no doubt
        let series = f["collana_id"].as_i64().unwrap_or(0);
        let saved = { let c = app.db(); catalog::entity_get(&c, "series", series)?["indice_online"].as_str().and_then(|s| serde_json::from_str::<Value>(s).ok()).unwrap_or(Value::Null) };
        let on = |n: &&&str| !services::is_off(&off, &n.to_lowercase().replace(' ', ""));
        match series_index::search(app, series, &json!({})) {
            // one that cannot be asked about is said so, and the others are asked all the same
            Err(_) => sources.extend(["Wikidata", "Open Library"].iter().filter(on).map(|n| source(n, "errore"))),
            Ok(v) if v["disattivato"] == true => sources.extend(["Wikidata", "Open Library"].iter().map(|n| source(n, "spenta"))),
            Ok(v) => {
                let all = v["items"].as_array().cloned().unwrap_or_default();
                let wrong: Vec<&str> = v["errori"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                let same = |x: &&Value| x["indice"]["fonte"] == saved["fonte"] && x["indice"]["codice"] == saved["codice"];
                match all.iter().find(same).or_else(|| all.iter().find(|x| x["sicuro"] == true)).map(|x| &x["indice"]) {
                    Some(i) => {
                        let (name, code) = (i["fonte"].as_str().unwrap_or(""), i["codice"].as_str().unwrap_or(""));
                        let by: Vec<String> = { let c = app.db(); rows(&c, "SELECT a.nome FROM libri l JOIN libri_autori j ON j.libro_id = l.id AND j.ruolo = 'principale' JOIN autori a ON a.id = j.autore_id WHERE l.collana_id = ? AND l.deleted_at IS NULL GROUP BY a.id ORDER BY count(*) DESC, a.id LIMIT 1", &[series.into()])?.iter().filter_map(|a| a["nome"].as_str().map(String::from)).collect() };
                        let titles: Vec<(i64, String)> = i["titoli"].as_object().into_iter().flatten().filter_map(|(n, t)| Some((n.parse().ok()?, t.as_str()?.to_string()))).collect();
                        numbers = Some(titles.iter().map(|t| t.0).collect());
                        found.extend(titles.into_iter().map(|(n, t)| Found { title: t, authors: by.clone(), date: None, isbn: None, number: Some(n.to_string()), language: None, source: if name == "Wikidata" { "Wikidata" } else { "Open Library" },
                            link: (name == "Wikidata" && re!(r"^Q\d+$").is_match(code)).then(|| format!("https://www.wikidata.org/wiki/{code}")), work: None }));
                        sources.push(source(name, "ok"));
                    }
                    // indexes there are, and none agrees with the volumes one has: which is the right one is chosen on the page of the series
                    None if !all.is_empty() => for n in all.iter().filter_map(|x| x["indice"]["fonte"].as_str()) { if !sources.iter().any(|s| s["nome"] == n) { sources.push(source(n, "da_scegliere")); } },
                    None => sources.extend(["Wikidata", "Open Library"].iter().filter(on).map(|n| source(n, if wrong.contains(n) { "errore" } else { "nessun_indice" }))),
                }
            }
        }
    }
    // a catalogue that answered, also to say that it has nothing, was asked: one out of reach was not
    let answered = sources.iter().any(|s| ["ok", "nessun_indice", "da_scegliere"].contains(&s["stato"].as_str().unwrap_or("")));
    routes::tx(app, |c| {
        let f = one(c, id)?;
        let from = f["dal"].as_str().and_then(|d| d.get(..4)?.parse::<i64>().ok()).unwrap_or(0) - 1;
        let (mine, alias) = (f["chiave"].as_str().unwrap_or(""), f["pseudonimo"].as_str().map(catalog::author_key));
        let before: Option<BTreeSet<i64>> = f["noti"].as_str().and_then(|n| serde_json::from_str(n).ok());
        let mut new = 0;
        // one row for each work: of the same one found twice, the first day it came out
        let mut works: Map<String, Value> = Map::new();
        for x in &found {
            let book = json!({ "titolo": x.title, "autori": x.authors.iter().map(|a| json!({ "nome": a })).collect::<Vec<_>>(), "tipo_media": "libro", "identificatori": { "ol_opera": x.work } });
            let number = x.number.as_deref().and_then(|n| n.parse::<i64>().ok());
            if let Some(n) = number {
                // of a series: what the index did not have the last time, and no volume of the series has
                if before.as_ref().is_none_or(|b| b.contains(&n)) { continue; }
                if c.query_row("SELECT EXISTS (SELECT 1 FROM libri l LEFT JOIN libri_collane j ON j.libro_id = l.id AND j.collana_id = ?1 WHERE l.deleted_at IS NULL AND ((l.collana_id = ?1 AND CAST(l.numero_serie AS INTEGER) = ?2) OR CAST(j.numero_serie AS INTEGER) = ?2))", params![f["collana_id"].as_i64(), n], |r| r.get(0))? { continue; }
            } else {
                // of an author: theirs, and out since the year before one began to follow
                if !x.authors.iter().map(|a| catalog::author_key(a)).any(|k| k == mine || Some(&k) == alias.as_ref()) { continue; }
                if x.date.as_deref().and_then(|d| d.get(..4)?.parse::<i64>().ok()).is_none_or(|y| y < from) { continue; }
            }
            let key = Some(works::key(&book)).filter(|k| !k.is_empty()).unwrap_or_else(|| format!("n{}", number.unwrap_or(0)));
            if !works::known(c, &book, None)?.is_empty() || x.isbn.as_ref().is_some_and(|i| c.query_row("SELECT EXISTS (SELECT 1 FROM libri WHERE deleted_at IS NULL AND (isbn13 = ?1 OR ean = ?1))", [i], |r| r.get(0)).unwrap_or(false)) { continue; }
            let row = json!({ "titolo": x.title, "autori": x.authors.join("; "), "data": x.date, "isbn": x.isbn, "numero": x.number, "lingua": x.language, "fonte": x.source, "indirizzo": x.link });
            match works.get(&key) {
                // a day says more than its year; of two days the first
                Some(o) if o["data"].as_str().is_some_and(|a| x.date.as_deref().is_none_or(|b| a.get(..4) < b.get(..4) || a.get(..4) == b.get(..4) && a.len() >= b.len())) => {}
                _ => { works.insert(key, row); }
            }
        }
        for (key, x) in &works {
            let s = |k: &str| x[k].as_str().map(String::from);
            new += c.execute("INSERT INTO main.novita (osservato_id, opera, titolo, autori, data, isbn, numero, lingua, fonte, indirizzo) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT (osservato_id, opera) DO NOTHING",
                params![id, key, s("titolo"), s("autori"), s("data"), s("isbn"), s("numero"), s("lingua"), s("fonte"), s("indirizzo")])? as i64;
        }
        let seen: Option<String> = numbers.as_ref().map(|n| json!(n.union(&before.unwrap_or_default()).collect::<Vec<_>>()).to_string()).or(f["noti"].as_str().map(String::from));
        c.execute("UPDATE main.osservati SET provato_il = datetime('now'), controllato_il = CASE WHEN ?1 THEN datetime('now') ELSE controllato_il END, esito = ?2, noti = ?3 WHERE id = ?4", params![answered, json!({ "fonti": sources }).to_string(), seen, id])?;
        Ok(new)
    })
}

/// Asks about those of `which`, a few at a call, and says how many are left for the next one.
fn round(app: &App, which: &str) -> Res<Value> {
    let todo = rows(&app.db(), &format!("{FOLLOWED} WHERE {which} ORDER BY o.provato_il IS NOT NULL, o.provato_il, o.id LIMIT {FEW}"), &[])?;
    let mut new = 0;
    for f in &todo { new += ask(app, f)?; }
    let left: i64 = app.db().query_row(&format!("SELECT count(*) FROM osservati o WHERE {which}"), [], |r| r.get(0))?;
    Ok(json!({ "controllati": todo.len(), "restano": left, "nuove": new }))
}
/// «Controlla ora»: one, or all those not asked in the last minutes.
pub fn check(app: &App, b: &Value) -> Res<Value> {
    match b["id"].as_i64() {
        Some(id) => { let f = one(&app.db(), id)?; Ok(json!({ "controllati": 1, "restano": 0, "nuove": ask(app, &f)? })) }
        None => round(app, "(o.provato_il IS NULL OR o.provato_il < datetime('now', '-10 minutes'))"),
    }
}
/// What the program asks by itself: each one once a week, tried again after an hour when no catalogue could be reached.
pub fn due(app: &App) -> Res<Value> {
    if db::setting(&app.db(), AUTO)?.as_deref() == Some("0") { return Ok(json!({ "spento": true, "controllati": 0, "restano": 0, "nuove": 0 })); }
    round(app, &format!("(o.controllato_il IS NULL OR o.controllato_il < datetime('now', '-{EVERY} days')) AND (o.provato_il IS NULL OR o.provato_il < datetime('now', '-1 hour'))"))
}
