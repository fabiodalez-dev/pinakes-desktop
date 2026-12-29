//! One in-process entry point for the interface: method + path -> reply.
use crate::{archive_xml, archives, attachments, authors, borrow, catalog, collections, comicvine, copies, db, desk, digital, dewey, diary, discogs, europeana, exchange, exemplars, fields, figures, history, isbn, items, labels, lang, loans, near, people, pictures, places, print, readers, reading, releases, replace, scan, scrape, services, story, tags, tidy, tmdb, types, whole, works, App, Error, Reply, Req, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

mod fill;
mod specific;

const KINDS: [&str; 5] = ["authors", "publishers", "series", "shelves", "genres"];
/// Settings the interface may write.
const SETTINGS: [&str; 45] = [crate::budget::KEYS[0], crate::budget::KEYS[1], crate::fulltext::SETTING, "librarything_key", "bgg_token", "metadati_automatici", "completa_automatico", "indici_automatici", releases::AUTO, "nome_lettore", "copia_digitali", crate::markdown::FOLDER, "europeana_key", "tema", "testo", "copertine", "densita", "accento", "sotto_copertina", "tmdb_key", "omdb_key", "comicvine_key", services::OFF, "area", "barra", "primi_passi", "lingua", "vista", "nome", "discogs_token", "google_key", "custom_url", "custom_key", "custom_timeout", "giorni_prestito", "ultimo_backup", "cartella_copie", crate::notices::ON, crate::notices::KINDS_KEY, crate::notices::AHEAD, crate::notices::HOUR, crate::lock::AFTER, crate::lock::HIDDEN, crate::lock::ICON, crate::lock::STAYS];
const UPDATES: &str = "https://api.github.com/repos/fabiodalez-dev/pinakes-desktop/releases/latest";
fn version(s: &str) -> Vec<u64> { s.split('.').map(|n| n.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)).collect() }
/// How the pages look: what each choice may be. Nothing chosen is the empty word.
fn look_ok(k: &str, v: &str) -> bool {
    let one = |l: &[&str]| v.is_empty() || l.contains(&v);
    match k {
        "giorni_prestito" => v.is_empty() || v.parse::<u16>().is_ok_and(|n| (1..=999).contains(&n)),
        "tema" => one(&["chiaro", "scuro"]),
        "testo" => one(&["piccolo", "grande", "enorme"]),
        "copertine" => one(&["piccole", "grandi"]),
        "densita" => one(&["fitta", "larga"]),
        "accento" => v.is_empty() || re!(r"^#[0-9a-fA-F]{6}$").is_match(v),
        "sotto_copertina" => one(&["nessuno"]) || v.split(',').all(|x| ["autore", "editore", "anno", "pagine", "posizione", "stato", "voto"].contains(&x)),
        _ => true,
    }
}

fn ok(v: Value) -> Res<Reply> {
    Ok(Reply::Json(200, v))
}
fn not_found() -> Error {
    Error::new(404, "Elemento non trovato.")
}
fn num(s: &str) -> Res<i64> {
    s.parse().map_err(|_| not_found())
}

/// The numbers in a list of the request.
fn list_of(b: &Value, k: &str) -> Vec<i64> { b[k].as_array().into_iter().flatten().filter_map(Value::as_i64).collect() }

/// Runs one change as a whole: it is either all kept or all undone.
pub(crate) fn tx<T>(app: &App, f: impl FnOnce(&Connection) -> Res<T>) -> Res<T> {
    let c = app.db();
    let t = c.unchecked_transaction()?;
    let v = f(&t)?;
    t.commit()?;
    Ok(v)
}

fn settings(c: &Connection) -> Res<Value> {
    let mut v = json!({});
    for k in SETTINGS {
        let value = db::setting(c, &fill::setting(c, k)?)?;
        v[k] = if k == "librarything_key" && value.as_ref().is_some_and(|s| !s.is_empty()) {
            json!(crate::librarything::MASK)
        } else { json!(value) };
    }
    Ok(v)
}

/// Deletes pictures no book has any more. One that a copy still names goes later, with the last such copy.
pub(crate) fn drop_covers(app: &App, names: &[&Value]) {
    let names: Vec<&str> = names.iter().filter_map(|n| n.as_str()).filter(|n| exchange::safe_name(n) || archives::is_file(n) || attachments::is_file(n) || crate::emeroteca::is_file(n)).collect();
    if names.is_empty() { return; }
    // when a copy cannot be read, better a picture too many than one too few
    let Ok(kept) = copies::named(app) else { return };
    for n in names.iter().filter(|n| !kept.contains(**n)) {
        pictures::remove(app, n);
    }
}

pub(crate) fn set_cover(app: &App, id: i64, bytes: &[u8]) -> Res<Value> {
    save_cover(app, id, bytes, false)
}

fn save_cover(app: &App, id: i64, bytes: &[u8], only_missing: bool) -> Res<Value> {
    if bytes.len() > 10 * 1024 * 1024 {
        return Err(Error::new(413, "L'immagine supera i 10 MB."));
    }
    let (ext, _) = scrape::image_kind(bytes).ok_or_else(|| Error::new(422, "Il file non è un'immagine JPEG, PNG, GIF o WebP."))?;
    let old = catalog::get(&app.db(), id)?;
    let name = format!("{id}-{}.{ext}", chrono::Utc::now().timestamp_micros());
    std::fs::write(app.dir.join("copertine").join(&name), bytes)?;
    let saved = tx(app, |c| story::around(c, id, || Ok(c.execute("UPDATE main.libri SET copertina = ?, updated_at = datetime('now') WHERE id = ? AND deleted_at IS NULL AND (NOT ? OR copertina IS NULL)", params![name, id, only_missing])?)));
    if !matches!(saved, Ok(1)) {
        drop_covers(app, &[&json!(name)]);
        saved?;
        if only_missing { return catalog::get(&app.db(), id); }
        return Err(not_found());
    }
    drop_covers(app, &[&old["copertina"]]);
    catalog::get(&app.db(), id)
}

/// Saves a book and then, outside the transaction, its cover. A cover that cannot be
/// downloaded is a warning: the book is already safe.
pub(crate) fn save_book(app: &App, id: Option<i64>, b: &Value) -> Res<Value> {
    let new = id.is_none();
    let id = tx(app, |c| catalog::save(c, id, b))?;
    // a film that has just come in has its votes at once; without them it is no less in the library
    if new && b["identificatori"]["imdb"].is_string() { let _ = votes(app, id); }
    let mut warn = Value::Null;
    if let Some(u) = b["copertina_url"].as_str().filter(|u| !u.is_empty()) {
        // an address that came from a catalogue was never seen by the person, who is told what is missing;
        // of one they wrote themselves, as the form says with `copertina_scritta`, they are told what is wrong with it
        let found = scrape::cover(&*web(app)?, u).map_err(|e| if e.status == 422 && b["copertina_scritta"] != true { Error::new(422, "Copertina non trovata.") } else { e });
        if let Err(e) = found.and_then(|i| set_cover(app, id, &i)) {
            warn = json!(e.msg);
        }
    }
    let mut v = catalog::get(&app.db(), id)?;
    if !warn.is_null() {
        v["avviso"] = warn;
    }
    Ok(v)
}

/// The network as the person wants it, without the services turned off.
pub(crate) fn web(app: &App) -> Res<std::sync::Arc<dyn scrape::Fetch>> {
    Ok(std::sync::Arc::new(services::Chosen { web: app.web.clone(), off: db::setting(&app.db(), services::OFF)?.unwrap_or_default() }))
}

/// Reads the votes of a film. Its number on IMDb is found first, if it is not known, and only when there is no doubt.
fn votes(app: &App, id: i64) -> Res<()> {
    let (web, k) = (web(app)?, keys(app)?);
    let key = k.omdb.as_deref().ok_or_else(|| Error::new(422, "Chiave di OMDb mancante: inseriscila nelle impostazioni."))?;
    let b = catalog::get(&app.db(), id)?;
    let mut imdb = b["identificatori"]["imdb"].as_str().map(String::from);
    if imdb.is_none() {
        let found = match items::by_number(&*web, &b["identificatori"], &k)? {
            Some(v) => Some(v),
            // what a doubtful guess has filled in cannot confirm the guess
            None if b["da_ricontrollare"] == 1 => None,
            None => named(app, &*web, &b, &k)?.filter(|f| f.sure && f.same).map(|f| f.item),
        };
        let n = found.map(|v| v["libro"]["identificatori"].clone()).filter(|n| n["imdb"].is_string());
        let n = n.ok_or_else(|| Error::new(404, "Numero IMDb non indicato: in Modifica scrivi il numero del film o incolla l'indirizzo della pagina."))?;
        imdb = n["imdb"].as_str().map(String::from);
        tx(app, |c| services::save_numbers(c, id, &services::missing(&b["identificatori"], &n)))?;
    }
    let all = services::read_votes(&*web, imdb.as_deref().unwrap_or(""), key)?;
    tx(app, |c| services::save_votes(c, id, &all))
}
/// Found by the title: `sure` when nothing else could be meant, `same` when who made it or the year agree too.
struct Named { item: Value, sure: bool, same: bool }
fn kind_of_book(app: &App, kind: &str) -> Res<bool> { Ok(types::list(&app.db())?.iter().any(|t| t["codice"] == kind && t["mostra"].as_array().is_some_and(|m| m.iter().any(|x| x == "isbn")))) }
/// A film, a record or a book found by its title.
fn named(app: &App, web: &dyn scrape::Fetch, b: &Value, k: &scrape::Keys) -> Res<Option<Named>> {
    let kind = b["tipo_media"].as_str().unwrap_or("libro");
    let title = b["titolo"].as_str().unwrap_or("");
    let who = b["autori"].as_array().unwrap().iter().find(|a| a["ruolo"] == "principale").and_then(|a| a["nome"].as_str());
    let q = format!("{title} {}", who.unwrap_or(""));
    // of a stamp or a tool the catalogues of books know nothing, and would give the book with that name
    if !kind_of_book(app, kind)? && !items::searched(kind, k) { return Ok(None); }
    let disc = items::searched(kind, k);
    let l = if disc { items::search(web, kind, if kind == "disco" { &q } else { title }, k)? } else { scrape::by_text(web, &q, k)? };
    let Some((x, sure)) = scrape::pick(l["items"].as_array().unwrap(), title, who, b["editori"][0]["nome"].as_str(), b["anno_pubblicazione"].as_i64()) else { return Ok(None) };
    // a film of thirty years later with the same title is another film; a year more or less is the date of a country
    let far = ["dvd", "videogioco", "gioco"].contains(&kind) && b["anno_pubblicazione"].as_i64().zip(x["anno"].as_i64()).is_some_and(|(a, b)| (a - b).abs() > 1);
    let sure = sure && !far;
    let same = who.is_some() || (!b["anno_pubblicazione"].is_null() && x["anno"] == b["anno_pubblicazione"]);
    // what has no ISBN has a way back of its own
    let item = if disc || x["rif"].is_string() { items::by_ref(web, x["rif"].as_str().unwrap_or(""), k)? } else { scrape::by_isbn(web, x["isbn"].as_str().unwrap_or(""), k)? };
    Ok(Some(Named { item, sure, same }))
}

fn keys(app: &App) -> Res<scrape::Keys> {
    let c = app.db();
    let off = db::setting(&c, services::OFF)?.unwrap_or_default();
    // the key of a service turned off stays written, and is not used
    let k = |n: &str| -> Res<Option<String>> { Ok(db::setting(&c, n)?.filter(|k| !k.is_empty() && !services::ALL.iter().any(|s| s.key == Some(n) && services::is_off(&off, s.id)))) };
    Ok(scrape::Keys { bgg:k("bgg_token")?, discogs: k("discogs_token")?, lingua: k("lingua")?.unwrap_or_default(), edizione: String::new(), added: crate::extensions::sources(&c)?, google: k("google_key")?, tmdb: k("tmdb_key")?, omdb: k("omdb_key")?, comicvine: k("comicvine_key")?, europeana: k("europeana_key")?, custom_url: k("custom_url")?, custom_key: k("custom_key")?, custom_timeout: k("custom_timeout")?.and_then(|n| n.parse().ok()) })
}

/// Fills the gaps of an item from the catalogues. What is already written stays.
/// With `by_title` an item without a code, or with one nobody knows, is looked for by its title.
/// Fills what an item lacks and remembers that the catalogues were asked, unless most of them could not answer.
fn enrich(app: &App, id: i64, by_title: bool) -> Res<Value> {
    let r = complete(app, id, by_title);
    let heard = match &r {
        Ok(_) => true,
        // one library that is closed for the night is no reason to ask all the others again
        Err(e) => { let n = |k: &str| e.data[k].as_array().map_or(0, |v| v.len()); [404, 422].contains(&e.status) && n("errori") * 2 <= n("fonti") }
    };
    // the votes of a film are read with the rest, and again only when a week has gone by
    let b = catalog::get(&app.db(), id)?;
    let old = (chrono::Local::now().date_naive() - chrono::Duration::days(7)).to_string();
    let fresh = b["valutazioni"][0]["letto_il"].as_str().is_some_and(|d| d > old.as_str());
    let read = if b["tipo_media"] == "dvd" && !fresh && keys(app)?.omdb.is_some() { Some(votes(app, id)) } else { None };
    // votes that could not be read today are wanted another day
    let later = match &read { Some(Err(e)) if ![404, 422].contains(&e.status) => Some(e.msg.clone()), _ => None };
    if heard && later.is_none() { tidy::asked(&app.db(), id)?; }
    if let Some(Ok(())) = read {
        let v = catalog::get(&app.db(), id)?;
        if v["valutazioni"] != b["valutazioni"] {
            let mut r = r.unwrap_or_else(|_| json!({ "completati": [], "sicuro": true }));
            r["completati"].as_array_mut().unwrap().push(json!("valutazioni"));
            r["libro"] = v;
            return Ok(r);
        }
    }
    r.map(|mut r| { if let Some(m) = later { r["avviso"] = json!(m); } r })
}

fn numbers(v: &Value) -> Vec<i64> { v.as_array().into_iter().flatten().filter_map(|i| i.as_i64()).collect() }

/// One item out of several; the one kept takes a cover it lacks as a picture of its own.
fn merge(app: &App, b: &Value) -> Res<Value> {
    let keep = b["tieni"].as_i64().ok_or_else(not_found)?;
    copies::make(app, &app.db(), "unione")?;
    let cover = tx(app, |c| tidy::merge(c, keep, &numbers(&b["altri"]), b["copie"].as_i64()))?;
    if let Some(n) = cover.filter(|n| exchange::safe_name(n)) {
        // without its picture the item is still one
        if let Ok(i) = std::fs::read(app.dir.join("copertine").join(n)) { set_cover(app, keep, &i)?; }
    }
    catalog::get(&app.db(), keep)
}

/// What the catalogues know of an item: from its number, its code, or its title when `by_title`.
struct Found { item: Value, sure: bool, guessed: bool, same: bool }
fn lookup(app: &App, b: &Value, by_title: bool) -> Res<Found> {
    let (web, mut k) = (web(app)?, keys(app)?);
    // the record knows which edition it is better than a catalogue that keeps them all under one number
    k.edizione = b["lingua"].as_str().unwrap_or("").into();
    let web = &*web;
    let t = |f: &str| b[f].as_str();
    let kind = t("tipo_media").unwrap_or("libro");
    let number = if items::searched(kind, &k) { items::by_number(web, &b["identificatori"], &k)? } else { None };
    let object = t("tipo_media").filter(|k| matches!(*k, "altro" | "libro" | "audiolibro" | "fumetto"))
        .filter(|_| code_of(b).is_none()).and_then(|kind| b["identificatori"]["wikidata"].as_str().map(|id|(kind,id)));
    let known = match (number,object) { (Some(v),_) => Ok(v), (None,Some((kind,id))) => {
        crate::metadata::object(web,id,&k.lingua,kind)
    }, (None,None) => match (code_of(b), t("ean").or(t("numero_catalogo").filter(|_| kind == "disco"))) {
        (Some(i), _) => scrape::by_isbn(web, i, &k),
        (_, Some(c)) => items::by_code(web, c, &k),
        _ => Err(Error::new(422, "Il libro non ha un ISBN.")),
    } };
    match known {
        Err(e) if by_title && !nameless(b) && [404, 422].contains(&e.status) => {
            let f = named(app, web, b, &k)?.ok_or_else(|| Error::new(404, "Nessun catalogo riconosce questo titolo."))?;
            Ok(Found { item: f.item, sure: f.sure, guessed: true, same: f.same })
        }
        r => Ok(Found { item: r?, sure: true, guessed: false, same: true }),
    }
}
/// The ISBN of a book, wherever it is written.
fn code_of(b: &Value) -> Option<&str> { b["isbn13"].as_str().or(b["isbn10"].as_str()).or(b["ean"].as_str().filter(|e| isbn::typed(e).is_some())) }
/// An item that came in as a code alone has the code for a title.
fn nameless(b: &Value) -> bool { ["isbn13", "isbn10", "ean"].iter().any(|k| b[*k].is_string() && b[*k] == b["titolo"]) }

/// What the catalogues say beside what is written, field by field, only where the two differ. Nothing is changed:
/// `trovato` is what to save to accept it.
fn compare(app: &App, id: i64) -> Res<Value> {
    // read before asking: the library must not stay locked while the catalogues answer
    let b = catalog::get(&app.db(), id)?;
    let f = lookup(app, &b, true)?;
    let b = catalog::get(&app.db(), id)?;
    let found = &f.item["libro"];
    let mut rows = vec![];
    for k in ["titolo", "sottotitolo", "autori", "editori", "anno_pubblicazione", "collana", "numero_serie", "edizione", "luogo_pubblicazione", "lingua", "original_languages", "numero_pagine", "formato", "tipo_media", "durata_minuti", "numero_catalogo", "paese",
        "isbn13", "isbn10", "ean", "classificazione_dewey", "classificazione_eta", "prezzo", "parole_chiave", "interpreti", "tracce", "personaggi", "arco", "piattaforma", "giocatori", "descrizione", "dimensioni", "extra", "identificatori", "copertina_url"] {
        let mut v = match (&found[k], found[k].as_str()) {
            (Value::Null, _) => continue,
            (_, Some(s)) => json!(match k { "descrizione" => crate::text::html_to_plain(s), "lingua" => crate::lang::normalize(s), "interpreti" | "tracce" => crate::text::lines(s), _ => crate::text::trim(s).into() }),
            (v, _) => v.clone(),
        };
        let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
        let name = |x: &Value| x["nome"].as_str().or(x.as_str()).unwrap_or("").to_string();
        let mut now = b[if k == "copertina_url" { "copertina" } else { k }].clone();
        let same = match k {
            // who has a part the catalogue does not speak of stays: only a new author takes the place of an author
            "autori" => {
                let new = list(&v);
                let kept: Vec<Value> = list(&now).into_iter().filter(|a| !new.iter().any(|n| n["ruolo"] == a["ruolo"])).map(|a| json!({ "nome": a["nome"], "ruolo": a["ruolo"] })).collect();
                v = json!(new.into_iter().chain(kept).collect::<Vec<_>>());
                now = json!(list(&now).iter().map(|a| json!({ "nome": a["nome"], "ruolo": a["ruolo"] })).collect::<Vec<_>>());
                let who = |v: &Value| { let mut l: Vec<_> = list(v).iter().map(|a| (catalog::author_key(&name(a)), a["ruolo"].to_string())).collect(); l.sort(); l };
                who(&now) == who(&v)
            }
            "editori" => { now = json!(list(&now).iter().map(name).collect::<Vec<_>>()); let l = |v: &Value| list(v).iter().map(|x| crate::text::fold(&name(x))).collect::<Vec<_>>(); l(&now) == l(&v) }
            "identificatori" | "extra" => {
                let new: serde_json::Map<String, Value> = v.as_object().into_iter().flatten().filter(|(s, n)| now[s.as_str()] != **n).map(|(s, n)| (s.clone(), n.clone())).collect();
                now = json!(now.as_object().into_iter().flatten().filter(|(s, _)| new.contains_key(*s)).map(|(s, n)| (s.clone(), n.clone())).collect::<serde_json::Map<_, _>>());
                v = json!(new);
                v == json!({})
            }
            // the other form of a code follows by itself, and the barcode of a book is its ISBN
            "isbn10" => found["isbn13"].is_string() || now == v,
            "ean" => v == found["isbn13"] || v == b["isbn13"] || now == v,
            _ => now == v,
        };
        if same || v == "" || v == json!([]) { continue; }
        let mut row = json!({ "campo": k, "ora": now, "trovato": v });
        // a text that is proposed says what it is written in, where its words make it clear: an English plot for an Italian edition is seen before it is taken
        let named = |t: &Value| t.as_str().and_then(crate::lang::guess).and_then(crate::lang::native);
        match k {
            "descrizione" | "parole_chiave" => if let Some(l) = named(&row["trovato"]) { row["lingua"] = json!(l); },
            "extra" => {
                let l: serde_json::Map<String, Value> = row["trovato"].as_object().into_iter().flatten().filter_map(|(f, t)| Some((f.clone(), json!(named(t)?)))).collect();
                if !l.is_empty() { row["lingue"] = json!(l); }
            }
            _ => {}
        }
        rows.push(row);
    }
    Ok(json!({ "campi": rows, "sicuro": f.sure, "fonti": f.item["fonti"] }))
}

/// Only propose text. A save is a separate operation with a check for intervening edits.
fn description(app: &App, id: i64) -> Res<Value> {
    let b = catalog::get(&app.db(), id)?;
    let mut choices = Vec::new();
    let result = lookup(app, &b, true);
    if let Ok(f) = &result {
        let found = &f.item["libro"];
        let d = crate::text::html_to_plain(found["descrizione"].as_str().unwrap_or(""));
        if !d.is_empty() {
            choices.push(json!({ "descrizione": d, "titolo": found["titolo"], "sicuro": f.sure && (!f.guessed || f.same), "fonte": f.item["fonte_descrizione"].as_str().or(f.item["fonti"][0].as_str()) }));
        }
    }
    if let (Some(t), Some(a), Some("libro" | "audiolibro" | "fumetto")) = (b["titolo"].as_str(), b["autori"][0]["nome"].as_str(), b["tipo_media"].as_str()) {
        let network = web(app)?;
        let lang = keys(app)?.lingua;
        if let Some(intro) = fill::article(&*network, t, a, &lang) {
            choices.push(json!({"descrizione":intro,"titolo":t,"fonte":"Wikipedia","sicuro":false}));
        }
        if choices.iter().all(|x| x["fonte"] == "Wikipedia") {
            if let Some(d) = scrape::work_details(&*network, t, a).ok().map(|w| w.description).filter(|d| !d.is_empty()) {
                choices.push(json!({"descrizione":d,"titolo":t,"fonte":"Open Library","sicuro":false}));
            }
        }
    }
    // each says its language, and the ones in the language of the edition, or else of who reads, come first: the order they were found in is kept among equals
    let wanted: Vec<String> = [&b["lingua"], result.as_ref().map_or(&Value::Null, |f| &f.item["libro"]["lingua"])].iter().flat_map(|l| crate::lang::codes(l.as_str().unwrap_or(""))).chain([keys(app)?.lingua]).collect();
    let tongue = |x: &Value| x["descrizione"].as_str().and_then(crate::lang::guess);
    for x in &mut choices { x["lingua"] = json!(tongue(x).and_then(crate::lang::native)); }
    choices.sort_by_key(|x| tongue(x).and_then(|l| wanted.iter().position(|w| w == l)).unwrap_or(wanted.len()));
    if choices.is_empty() {
        if let Err(e) = result { if !matches!(e.status, 404 | 422) { return Err(e); } }
    }
    let mut preview = choices.first().cloned().unwrap_or_else(||json!({}));
    preview["precedente"] = b["descrizione"].clone();
    preview["alternative"] = json!(choices);
    Ok(preview)
}

fn complete(app: &App, id: i64, by_title: bool) -> Res<Value> {
    let asked = catalog::get(&app.db(), id)?;
    let Found { item: found, sure, guessed, same } = lookup(app, &asked, by_title)?;
    // the lookup took seconds: read the item again, it may have been edited meanwhile
    let b = catalog::get(&app.db(), id)?;
    // what was found is of the code it was asked with, or of the title when there was none: under another one it is another book
    if ["isbn10", "isbn13", "ean", "numero_catalogo", "identificatori", "tipo_media"].iter().any(|k| asked[*k] != b[*k]) || guessed && (asked["titolo"] != b["titolo"] || asked["autori"] != b["autori"]) {
        return Err(Error::new(409, "La scheda è cambiata. Riaprila e riprova."));
    }
    let (book, nameless) = (code_of(&b), nameless(&b));
    let coded = ["isbn10", "isbn13", "ean"].iter().any(|k| !b[*k].is_null());
    let (mut set, mut filled) = (json!({}), vec![]);
    for (k, v) in found["libro"].as_object().unwrap() {
        let empty = match k.as_str() {
            // a translator alone still wants an author
            "autori" => b[k].as_array().is_none_or(|a| !a.iter().any(|x| x["ruolo"] == "principale")),
            "editori" => b[k].as_array().is_none_or(|a| a.is_empty()),
            // The first ISBN of a work might belong to another edition. The dedicated
            // queue checks editions by title, author, publisher and language instead.
            "copertina_url" => b["copertina"].is_null() && !(guessed && matches!(b["tipo_media"].as_str(),Some("libro" | "audiolibro" | "fumetto"))),
            "titolo" => nameless,
            // a guess is good for a plot, not for the number of the edition
            "identificatori" => {
                let new = services::missing(&b[k], v);
                if sure && same && !new.as_object().unwrap().is_empty() { set[k] = new; filled.push(k.clone()); }
                false
            }
            "extra" => {
                if sure && same {
                    let mut missing = services::missing(&b[k],v);
                    if !scrape::same_year(&b["anno_pubblicazione"], &missing["data_pubblicazione"]) { missing.as_object_mut().unwrap().shift_remove("data_pubblicazione"); }
                    if let Some(fields)=missing.as_object().filter(|m|!m.is_empty()) {
                        filled.extend(fields.keys().map(|key|format!("extra.{key}")));
                        set[k]=missing;
                    }
                }
                false
            }
            // a code found through the title is taken unless another item here already has it
            "isbn10" | "isbn13" | "ean" => guessed && !coded && owned(app, v.as_str().unwrap_or(""))?.is_null(),
            // a list rarely says that a row is a record
            "tipo_media" => b[k] == "libro" && v != "libro" && book.is_none(),
            // the record names its series and its printing: the number of another series, the year of another date are not its own
            "numero_serie" => b[k].is_null() && (b["collana"].is_null() || scrape::same_series(&b["collana"], &found["libro"]["collana"])),
            "anno_pubblicazione" => b[k].is_null() && scrape::same_year(v, &b["extra"]["data_pubblicazione"]),
            k => b[k].is_null(),
        };
        if empty && !v.is_null() {
            let have = b["autori"].as_array().unwrap();
            set[k] = if k == "autori" && !have.is_empty() {
                let new = v.as_array().unwrap().iter().filter(|a| a["ruolo"] == "principale").cloned();
                let new: Vec<Value> = new.chain(have.iter().map(|a| json!({ "id": a["id"], "ruolo": a["ruolo"] }))).collect();
                if new.len() == have.len() { continue; }
                json!(new)
            } else { v.clone() };
            filled.push(k.clone());
        }
    }
    if filled.is_empty() {
        return Ok(json!({ "libro": b, "completati": [], "sicuro": sure }));
    }
    // it stays marked until its owner says that this is the edition on the shelf
    if !sure { set["da_ricontrollare"] = json!(1); }
    story::found(found["fonti"].as_array().into_iter().flatten().filter_map(Value::as_str));
    Ok(json!({ "libro": save_book(app, Some(id), &set)?, "completati": filled, "sicuro": sure }))
}

fn bulk(app: &App, b: &Value) -> Res<Value> {
    let ids: Vec<i64> = b["ids"].as_array().into_iter().flatten().filter_map(|i| i.as_i64()).collect();
    if ids.is_empty() {
        return Err(Error::new(422, "Nessun libro selezionato."));
    }
    let (mut done, mut errors) = (0, vec![]);
    let c = app.db();
    if ids.len() > 1 { copies::make(app, &c, "modifica")?; }
    let t = c.unchecked_transaction()?;
    for id in ids {
        t.execute_batch("SAVEPOINT uno")?;
        let r = (|| -> Res<bool> {
            if b["elimina"] == true {
                return catalog::delete(&t, id);
            }
            let old = catalog::get(&t, id)?;
            let mut set = if b["set"].is_object() { b["set"].clone() } else { json!({}) };
            for (add, list) in [("aggiungi_autori", "autori"), ("aggiungi_editori", "editori")] {
                if let Some(new) = b[add].as_array() {
                    let mut all: Vec<Value> = old[list].as_array().unwrap().iter().map(|a| json!({ "id": a["id"], "ruolo": a["ruolo"] })).collect();
                    all.extend(new.iter().cloned());
                    set[list] = json!(all);
                }
            }
            if let Some(w) = b["aggiungi_parole"].as_str() {
                let mut all: Vec<String> = vec![];
                for p in old["parole_chiave"].as_str().unwrap_or("").split(',').chain(w.split(',')).map(crate::text::collapse) {
                    if !p.is_empty() && !all.iter().any(|x| x.to_lowercase() == p.to_lowercase()) {
                        all.push(p);
                    }
                }
                set["parole_chiave"] = json!(all.join(", "));
            }
            story::around(&t, id, || {
                catalog::save(&t, Some(id), &set)?;
                tags::put(&t, id, &b["aggiungi_tag"])?;
                tags::take(&t, id, &list_of(b, "togli_tag"))
            })?;
            Ok(true)
        })();
        match r {
            Ok(x) => done += x as i64,
            Err(e) => {
                t.execute_batch("ROLLBACK TO uno")?;
                errors.push(json!({ "id": id, "errore": e.msg }));
            }
        }
        t.execute_batch("RELEASE uno")?;
    }
    t.commit()?;
    Ok(json!({ "fatti": done, "errori": errors }))
}

/// An answer says which operation of the history it wrote, for who wants to take it back.
fn told(app: &App, mut v: Value) -> Value {
    if let Some(g) = story::written(&app.db()) { v["gruppo"] = json!(g); }
    v
}

/// Puts back a row of the history, or a whole operation: all of it or nothing.
fn put_back(app: &App, book: Option<i64>, which: (&str, i64), r: &Req) -> Res<Reply> {
    let anyway = r.json()?["comunque"] == true;
    let (done, spare) = tx(app, |c| story::restore(c, &app.dir, book, which, anyway))?;
    // a picture that has just lost its item is young again: the sweep leaves it an hour, for who takes this back
    for n in spare.iter().filter(|n| exchange::safe_name(n)) {
        let _ = std::fs::File::options().write(true).open(app.dir.join("copertine").join(n)).and_then(|f| f.set_modified(std::time::SystemTime::now()));
    }
    ok(told(app, json!({ "ripristinati": done })))
}

pub fn route(app: &App, r: &Req) -> Res<Reply> {
    let p = r.parts().ok_or_else(not_found)?;
    let m = r.method.as_str();
    // all that one request changes in the items is one operation of their history
    let _op = story::Op::new(if p.first() == Some(&"import") { "importazione" } else { "mano" });
    match (m, p.as_slice()) {
        // ---- what left for good, the orders on their way, what was spent against what was meant to be
        (_, ["books", _, "leave"] | ["left", ..] | ["stats", "left"]) => crate::leave::route(app, m, &p, r),
        (_, ["books", _, "order"] | ["orders"]) => crate::orders::route(app, m, &p, r),
        ("GET", ["stats", "budget"]) => ok(crate::budget::year(&app.db(), r)?),
        // ---- books
        ("GET", ["books"]) => ok(catalog::list(&app.db(), r, false)?),
        ("POST", ["books"]) => {
            let mut v = save_book(app, None, &r.json()?)?;
            // what comes in may be a work that is already here in another edition
            v["altre_edizioni"] = works::editions(&app.db(), v["id"].as_i64().unwrap_or(0))?["items"].take();
            Ok(Reply::Json(201, v))
        }
        ("POST", ["books", "replace"]) => ok(told(app, replace::run(app, &r.json()?)?)),
        ("POST", ["books", "bulk"]) => ok(told(app, bulk(app, &r.json()?)?)),
        // what is written almost like the words looked for
        ("GET", ["books", "near"]) => ok(near::near(&app.db(), r)?),
        // everything a search finds, to choose it all at once
        ("GET", ["books", "ids"]) => ok(json!({ "ids": catalog::ids(&app.db(), r)? })),
        // what "complete the library" goes through
        ("GET", ["books", "missing-media"]) => ok(fill::queue(&app.db())?),
        ("POST", ["books", id, "fill-media"]) => ok(told(app, fill::one(app, num(id)?, &r.json()?)?)),
        ("GET", ["books", "specific"]) => ok(specific::queue(&app.db())?),
        ("POST", ["books", id, "specific"]) => ok(told(app, specific::fill(app,num(id)?,&r.json()?)?)),
        ("GET", ["books", "incomplete"]) => ok(tidy::incomplete(&app.db(), r.q("tutti") == "1")?),
        ("GET", ["tidy"]) => ok(tidy::overview(&app.db())?),
        ("POST", ["tidy", "apart"]) => { tidy::keep_apart(&app.db(), &numbers(&r.json()?["ids"]))?; ok(json!({})) }
        ("POST", ["books", "merge"]) => ok(told(app, merge(app, &r.json()?)?)),
        ("GET", ["books", id]) => {
            let c = app.db();
            ok(dewey::with_name(&c, catalog::get(&c, num(id)?)?)?)
        }
        ("PUT", ["books", id]) => {
            let b = r.json()?;
            // what was chosen among the answers of the catalogues says where it was found
            story::found(b["fonti"].as_array().into_iter().flatten().filter_map(Value::as_str));
            ok(told(app, save_book(app, Some(num(id)?), &b)?))
        }
        // the history of an item is of who keeps the library: home.rs shuts these to everybody else
        ("GET", ["books", id, "history"]) => ok(story::list(&app.db(), num(id)?, r)?),
        ("POST", ["books", id, "history", row, "restore"]) => put_back(app, Some(num(id)?), ("id", num(row)?), r),
        ("POST", ["books", id, "history", "group", n, "restore"]) => put_back(app, Some(num(id)?), ("gruppo", num(n)?), r),
        // an operation that went through many items, taken back in all of them
        ("POST", ["books", "history", "group", n, "restore"]) => put_back(app, None, ("gruppo", num(n)?), r),
        ("DELETE", ["books", id]) => {
            tx(app, |c| catalog::delete(c, num(id)?))?;
            ok(json!({}))
        }
        ("POST", ["books", id, "restore"]) => {
            tx(app, |c| catalog::restore(c, num(id)?))?;
            ok(catalog::get(&app.db(), num(id)?)?)
        }
        ("GET", ["books", id, "description"]) => ok(description(app, num(id)?)?),
        ("PUT", ["books", id, "description"]) => {
            let (id, body) = (num(id)?, r.json()?);
            story::found(body["fonte"].as_str());
            ok(told(app, tx(app, |c| {
                let prev = catalog::get(c, id)?;
                if prev["descrizione"] != body["precedente"] { return Err(Error::new(409, "La scheda è cambiata. Riaprila e riprova.")); }
                let d = body["descrizione"].as_str().map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| Error::new(422, "Valore non valido."))?;
                catalog::save(c, Some(id), &json!({"descrizione":d}))?;
                Ok(json!({"salvato":true}))
            })?))
        }
        ("GET", ["books", id, "compare"]) => ok(compare(app, num(id)?)?),
        ("POST", ["books", id, "enrich"]) => ok(told(app, enrich(app, num(id)?, r.q("titolo") == "1")?)),
        ("POST", ["books", id, "ratings"]) => { votes(app, num(id)?)?; ok(catalog::get(&app.db(), num(id)?)?) }
        ("GET", ["books", id, "market"]) => ok(discogs::market(app, &*web(app)?, &keys(app)?, num(id)?)?),
        // the folder is one of this computer: the home network never gets here, as with everything that imports
        ("POST", ["import", "calibre", rest @ ..]) => ok(crate::calibre::route(app, rest, r)?),
        (m, ["import", "clippings", rest @ ..]) => ok(crate::clippings::route(app, m, rest, r)?),
        ("GET", ["import", "discogs"]) => ok(discogs::account(&*web(app)?, &keys(app)?)?),
        ("POST", ["import", "discogs"]) => ok(discogs::import(app, &*web(app)?, &keys(app)?, r)?),
        ("POST", ["books", id, "cover"]) => ok(told(app, set_cover(app, num(id)?, &r.body)?)),
        ("POST", ["books", id, "cover-url"]) => {
            let request = r.json()?;
            let img = scrape::cover(&*web(app)?, request["url"].as_str().unwrap_or(""))?;
            ok(told(app, save_cover(app, num(id)?, &img, request["mancante"] == true)?))
        }
        ("DELETE", ["books", id, "cover"]) => {
            let b = catalog::get(&app.db(), num(id)?)?;
            tx(app, |c| story::around(c, num(id)?, || Ok(c.execute("UPDATE main.libri SET copertina = NULL WHERE id = ?", [num(id)?])?)))?;
            // kept on request for who changes their mind: young again, it goes an hour later with the pictures nobody names
            if r.q("tieni") == "1" {
                if let Some(n) = b["copertina"].as_str().filter(|n| exchange::safe_name(n)) {
                    let _ = std::fs::File::options().write(true).open(app.dir.join("copertine").join(n)).and_then(|f| f.set_modified(std::time::SystemTime::now()));
                }
            } else {
                drop_covers(app, &[&b["copertina"]]);
            }
            let b = catalog::get(&app.db(), num(id)?)?;
            ok(told(app, b))
        }
        // the cover just taken away, while its file is still there: one of this book only, and only where there is none now
        ("POST", ["books", id, "cover", "restore"]) => {
            let (id, request) = (num(id)?, r.json()?);
            let name = request["copertina"].as_str().unwrap_or("");
            let gone = || Error::new(409, "La copertina non c'è più.");
            if !(name.starts_with(&format!("{id}-")) && exchange::safe_name(name) && app.dir.join("copertine").join(name).is_file()) { return Err(gone()); }
            if tx(app, |c| story::around(c, id, || Ok(c.execute("UPDATE main.libri SET copertina = ?, updated_at = datetime('now') WHERE id = ? AND deleted_at IS NULL AND copertina IS NULL", params![name, id])?)))? != 1 { return Err(gone()); }
            let b = catalog::get(&app.db(), id)?;
            ok(told(app, b))
        }
        // a cover found on the internet, shown before the book is saved
        ("GET", ["covers", "remote"]) => {
            let bytes = scrape::cover(&*web(app)?, r.q("url"))?;
            let mime = scrape::image_kind(&bytes).map(|k| k.1).unwrap_or("").into();
            Ok(Reply::File { name: "copertina".into(), mime, bytes })
        }
        ("GET", ["covers", id]) => {
            let file = |n: &str| std::fs::read(app.dir.join("copertine").join(n)).map_err(|_| not_found());
            // the page already says which picture it wants: the covers do not wait for a long import to end
            let known = Some(r.q("v").to_string()).filter(|n| n.starts_with(&format!("{id}-")) && exchange::safe_name(n) && app.dir.join("copertine").join(n).is_file());
            let name = match known {
                Some(n) => n,
                None => app.db().query_row("SELECT copertina FROM libri WHERE id = ?", [num(id)?], |r| r.get::<_, Option<String>>(0))?.filter(|n| exchange::safe_name(n)).ok_or_else(not_found)?,
            };
            if r.q("mini") == "1" {
                if let Some(bytes) = pictures::small(app, &name) { return Ok(Reply::File { name, mime: "image/jpeg".into(), bytes }); }
            }
            let bytes = file(&name)?;
            let mime = scrape::image_kind(&bytes).map(|k| k.1).unwrap_or("application/octet-stream").into();
            Ok(Reply::File { name, mime, bytes })
        }
        // ---- trash
        ("DELETE", ["trash"]) | ("DELETE", ["trash", _]) => {
            let only = p.get(1).map(|i| num(i)).transpose()?;
            copies::make(app, &app.db(), "cestino")?;
            let gone = tx(app, |c| {
                let mut x = catalog::rows(c, "SELECT id, copertina FROM main.libri WHERE deleted_at IS NOT NULL AND uscito = 0 AND (?1 IS NULL OR id = ?1)", &[only.map(rusqlite::types::Value::Integer).unwrap_or(rusqlite::types::Value::Null)])?;
                for b in &mut x {
                    b["foto"] = json!(catalog::rows(c, "SELECT file FROM foto WHERE libro_id = ?1 UNION ALL SELECT file FROM allegati WHERE libro_id = ?1", &[rusqlite::types::Value::Integer(b["id"].as_i64().unwrap_or(0))])?);
                    c.execute("DELETE FROM main.libri WHERE id = ?", [b["id"].as_i64()])?;
                }
                Ok(x)
            })?;
            digital::tidy(app, &app.db());
            drop_covers(app, &gone.iter().flat_map(|b| std::iter::once(&b["copertina"]).chain(b["foto"].as_array().into_iter().flatten().map(|f| &f["file"]))).collect::<Vec<_>>());
            ok(json!({ "eliminati": gone.len() }))
        }
        // ---- catalogues on the internet
        ("GET", ["lookup"]) => {
            let (k, code) = (keys(app)?, r.q("isbn"));
            let mut v = if !r.q("rif").is_empty() { items::by_ref(&*web(app)?, r.q("rif"), &k)? }
                // a barcode that is no ISBN is on a record, or on something no free catalogue knows
                else if isbn::typed(code).is_none() && (isbn::normalize_ean(code).is_some() || r.q("tipo") == "disco") { items::by_code(&*web(app)?, code, &k)? }
                else { scrape::by_isbn(&scrape::Hurried::new(web(app)?, std::time::Duration::from_secs(3)), code, &k)? };
            v["posseduto"] = owned(app, v["libro"]["ean"].as_str().unwrap_or(code))?;
            v["altre_edizioni"] = json!(works::known(&app.db(), &v["libro"], v["posseduto"]["id"].as_i64())?);
            ok(v)
        }
        ("GET", ["lookup", "search"]) => {
            let k = keys(app)?;
            let mut v = if items::searched(r.q("tipo"), &k) { items::search(&*web(app)?, r.q("tipo"), r.q("q"), &k)? } else { scrape::by_text(&*web(app)?, r.q("q"), &k)? };
            for i in v["items"].as_array_mut().unwrap() {
                i["posseduto"] = owned(app, i["isbn"].as_str().unwrap_or(""))?;
            }
            ok(v)
        }
        // asked only when somebody presses the button: which version is the last one
        ("GET", ["update"]) => {
            let last = scrape::get_json(&*app.web, UPDATES, None).map_err(|_| Error::new(502, "Controllo non riuscito: verifica la connessione e riprova."))?;
            let tag = last.as_ref().and_then(|v| v["tag_name"].as_str()).map(|t| t.trim_start_matches('v').to_string());
            let newer = tag.as_deref().is_some_and(|t| version(t) > version(env!("CARGO_PKG_VERSION")));
            ok(json!({ "versione": env!("CARGO_PKG_VERSION"), "ultima": tag, "nuova": newer, "pagina": "https://github.com/fabiodalez-dev/pinakes-desktop/releases/latest" }))
        }
        // so many a year; none, or zero, takes the goal away
        ("PUT", ["goal", year]) => {
            let (year, n) = (num(year)?, r.json()?["n"].as_i64().unwrap_or(0).clamp(0, 9999));
            if !(1900..=2999).contains(&year) { return Err(not_found()); }
            tx(app, |c| { let k = readers::mine(c, &format!("obiettivo_{year}"))?; if n == 0 { c.execute("DELETE FROM impostazioni WHERE chiave = ?", [&k])?; Ok(()) } else { db::set_setting(c, &k, &n.to_string()) } })?;
            ok(json!({}))
        }
        // ---- the people of the house
        ("GET", ["readers"]) => { let v = json!({ "items": readers::list(&app.db())?, "ora": readers::id() }); ok(v) }
        ("POST", ["readers"]) => { let b = r.json()?; let id = tx(app, |c| readers::save(c, None, &b))?; Ok(Reply::Json(201, readers::get(&app.db(), id)?)) }
        ("PUT", ["readers", "now"]) => {
            let who = r.json()?["id"].as_i64();
            tx(app, |c| { let k = who.map(|i| readers::get(c, i)).transpose()?; db::set_setting(c, readers::NOW, k.as_ref().and_then(|k| k["codice"].as_str()).unwrap_or("")) })?;
            ok(json!({}))
        }
        ("PUT", ["readers", id]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| readers::save(c, Some(id), &b))?; ok(readers::get(&app.db(), id)?) }
        ("DELETE", ["readers", id]) => {
            let id = num(id)?;
            copies::make(app, &app.db(), "eliminazione")?;
            let code = tx(app, |c| readers::delete(c, id))?;
            crate::home::forget(app, &code)?;
            ok(json!({}))
        }
        ("GET", ["books", id, "hidden"]) => ok(json!({ "items": readers::hidden(&app.db(), num(id)?)? })),
        ("PUT", ["books", id, "hidden"]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| readers::hide(c, &[id], &list_of(&b, "lettori")))?; ok(json!({})) }
        // the state said by one button, and the way back
        ("POST", ["books", id, "state"]) => { let (id, b) = (num(id)?, r.json()?); ok(json!({ "annulla": tx(app, |c| diary::choose(c, id, &b))? })) }
        ("PUT", ["books", id, "state"]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| diary::take_back(c, id, &b))?; ok(json!({})) }
        ("PUT", ["books", id, "wish"]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| readers::wish(c, id, b["desidera"] == true))?; ok(catalog::get(&app.db(), id)?) }
        // the codes in a frame of the camera, or in a photograph
        ("GET", ["scan", "queue"]) => ok(scan::pending(&app.db(), None)?),
        ("PUT", ["scan", "queue"]) => ok(tx(app, |c| scan::pending(c, Some(&r.json()?)))?),
        ("POST", ["scan"]) => ok(json!({ "codici": scan::read(&r.body, r.q("molti") == "1")? })),
        // the files one reads or listens to
        (m, ["ereaders", ..] | ["books", _, "send", ..]) => ok(crate::ereaders::route(app, m, &p, r)?),
        (m, ["program"]) => ok(crate::program::route(app, m, &["program"], r)?),
        (m, ["news", rest @ ..]) => crate::news::route(app, m, rest, r),
        (m, ["folders", rest @ ..]) => ok(crate::followed::route(app, m, rest, r)?),
        (m, ["digital", rest @ ..]) => digital::route(app, m, rest, r),
        // a photograph of a shelf: the words on the spines, and which books they are
        ("GET", ["spines"]) => ok(json!({ "legge": crate::spines::reads() })),
        ("POST", ["spines"]) => { static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(()); let _one = ONE.lock().unwrap_or_else(|p| p.into_inner()); ok(json!({ "righe": crate::spines::read(&r.body)? })) }
        ("GET", ["spines", "match"]) => {
            let k = keys(app)?;
            let mut v = crate::spines::find(app, r.q("q"), |q| scrape::by_text(&*web(app)?, q, &k))?;
            for i in v["items"].as_array_mut().into_iter().flatten() { i["posseduto"] = owned(app, i["isbn"].as_str().unwrap_or(""))?; }
            ok(v)
        }
        // the library on the phones at home
        (m, ["periodicals", rest @ ..]) => crate::emeroteca::route(app, m, rest, r),
        ("GET", ["api", "openapi.json"]) => Ok(Reply::File { name: "pinakes-openapi.json".into(), mime: "application/json".into(), bytes: serde_json::to_vec_pretty(&crate::api::description(app))? }),
        (m, ["api", rest @ ..]) => ok(crate::api::route(app, m, rest, r)?),
        (m, ["net", rest @ ..]) => ok(crate::home::route(app, m, rest, r)?),
        (m, ["moving", rest @ ..]) => crate::moving::route(app, m, rest, r),
        (m, ["lock", rest @ ..]) => ok(crate::lock::route(app, m, rest, r)?),
        // a list of codes pasted from anywhere: which are good, wrong, written twice, already here
        ("POST", ["codes"]) => ok(codes(app, r.json()?["testo"].as_str().unwrap_or(""))?),
        ("GET", ["owned"]) => ok(json!({ "libro": owned(app, r.q("isbn"))? })),
        // ---- the diary of an item: readings, notes, photographs
        ("GET", ["books", id, "diary"]) => ok(diary::of(&app.db(), num(id)?)?),
        // ---- a work and its editions
        ("GET", ["books", id, "editions"]) => ok(works::editions(&app.db(), num(id)?)?),
        ("PUT", ["books", id, "work"]) => { let (id, b) = (num(id)?, r.json()?); ok(tx(app, |c| works::decide(c, id, &b))?) }
        ("GET", ["works", "known"]) => {
            let b = json!({ "titolo": r.q("titolo"), "autori": [r.q("autore")], "tipo_media": Some(r.q("tipo_media")).filter(|m| !m.is_empty()).unwrap_or("libro"), "extra": { "titolo_originale": r.q("titolo_originale") } });
            ok(json!({ "items": works::known(&app.db(), &b, r.q("salta").parse().ok())? }))
        }
        // ---- what is new from the authors and the series one follows: nothing is asked of a catalogue for who is not followed
        ("GET", ["releases"]) => ok(releases::list(&app.db())?),
        ("GET", ["releases", "count"]) => ok(releases::count(&app.db())?),
        ("GET", ["releases", "follow"]) => ok(releases::following(&app.db(), r.q("autore").parse().ok(), r.q("collana").parse().ok())?),
        ("POST", ["releases", "follow"]) => { let b = r.json()?; ok(tx(app, |c| releases::follow(c, &b))?) }
        ("PUT", ["releases", "follow", id]) => { let (id, b) = (num(id)?, r.json()?); ok(tx(app, |c| releases::change(c, id, &b))?) }
        ("DELETE", ["releases", "follow", id]) => { let id = num(id)?; ok(tx(app, |c| releases::unfollow(c, id))?) }
        ("POST", ["releases", "check"]) => ok(releases::check(app, &r.json()?)?),
        ("POST", ["releases", "due"]) => ok(releases::due(app)?),
        ("PUT", ["releases", id]) => { let (id, b) = (num(id)?, r.json()?); ok(tx(app, |c| releases::set(c, id, &b))?) }
        ("POST", ["releases", id, "wish"]) => { let id = num(id)?; ok(tx(app, |c| releases::wish(c, id))?) }
        ("POST", ["books", id, "readings"]) => { let (id, b) = (num(id)?, r.json()?); Ok(Reply::Json(201, json!({ "id": tx(app, |c| diary::reading(c, Some(id), None, &b))? }))) }
        ("PUT", ["readings", id]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| diary::reading(c, None, Some(id), &b))?; ok(json!({})) }
        ("DELETE", ["readings", id]) => { let id = num(id)?; tx(app, |c| diary::forget_reading(c, id))?; ok(json!({})) }
        ("POST", ["books", id, "sessions"]) => { let (id, b) = (num(id)?, r.json()?); Ok(Reply::Json(201, json!({ "id": tx(app, |c| reading::sitting(c, Some(id), None, &b))? }))) }
        ("PUT", ["sessions", id]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| reading::sitting(c, None, Some(id), &b))?; ok(json!({})) }
        ("DELETE", ["sessions", id]) => { let id = num(id)?; tx(app, |c| diary::drop_row(c, "sedute", id))?; ok(json!({})) }
        // ---- the habit of every day, the sittings behind its figures, and this day in other years
        ("GET", ["reading", "habit"]) => ok(reading::habit(&app.db(), chrono::Local::now().date_naive())?),
        ("PUT", ["reading", "habit"]) => { let (b, day) = (r.json()?, chrono::Local::now().date_naive()); ok(tx(app, |c| { reading::aim(c, &b, day)?; reading::habit(c, day) })?) }
        ("GET", ["sessions"]) => ok(reading::list(&app.db(), r)?),
        // the first look of a day chooses its quotation, and writes which
        ("GET", ["overview", "today"]) => ok(tx(app, |c| crate::today::show(c, chrono::Local::now().date_naive()))?),
        ("POST", ["overview", "today"]) => ok(tx(app, |c| crate::today::another(c, chrono::Local::now().date_naive()))?),
        ("PUT", ["overview", "today"]) => { let yes = match &r.json()?["mostra"] { Value::Bool(b) => *b, v => [0, 1].contains(&v.as_i64().unwrap_or(-1)).then(|| v == 1).ok_or_else(|| Error::new(422, "Valore non valido."))? }; tx(app, |c| crate::today::keep(c, yes))?; ok(json!({})) }
        ("GET", ["timer"]) => ok(reading::timer(&app.db())?),
        ("POST", ["timer"]) => { let b = r.json()?; ok(tx(app, |c| reading::turn(c, &b))?) }
        ("POST", ["books", id, "notes"]) => { let (id, b) = (num(id)?, r.json()?); Ok(Reply::Json(201, json!({ "id": tx(app, |c| diary::note(c, Some(id), None, &b))? }))) }
        ("PUT", ["notes", id]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| diary::note(c, None, Some(id), &b))?; ok(json!({})) }
        ("DELETE", ["notes", id]) => { let id = num(id)?; tx(app, |c| diary::drop_row(c, "appunti", id))?; ok(json!({})) }
        ("POST", ["books", id, "photos"]) => Ok(Reply::Json(201, diary::photo(app, num(id)?, r.q("prestito").parse().ok(), r.q("momento"), r.q("didascalia"), &r.body)?)),
        ("PUT", ["photos", id]) => {
            let (id, b) = (num(id)?, r.json()?);
            tx(app, |c| { diary::one(c, "foto", id)?; Ok(c.execute("UPDATE main.foto SET didascalia = ? WHERE id = ?", params![b["didascalia"].as_str().map(|s| s.trim()).filter(|s| !s.is_empty()), id])?) })?;
            ok(json!({}))
        }
        ("DELETE", ["photos", id]) => {
            let f = diary::one(&app.db(), "foto", num(id)?)?;
            tx(app, |c| diary::drop_row(c, "foto", f["id"].as_i64().unwrap_or(0)))?;
            drop_covers(app, &[&f["file"]]);
            ok(json!({}))
        }
        // a photograph of one's own as the cover: a picture apart, each can go without the other
        ("POST", ["photos", id, "cover"]) => {
            let f = diary::one(&app.db(), "foto", num(id)?)?;
            let name = f["file"].as_str().filter(|n| exchange::safe_name(n)).ok_or_else(not_found)?;
            let img = std::fs::read(app.dir.join("copertine").join(name)).map_err(|_| not_found())?;
            ok(set_cover(app, f["libro_id"].as_i64().unwrap_or(0), &img)?)
        }
        // ---- kinds of items, fields and tags made at home
        ("GET", ["types"]) => ok(json!({ "items": types::list(&app.db())?, "icone": types::ICONS, "mostra": types::SHOWS })),
        ("POST", ["types"]) => { let b = r.json()?; Ok(Reply::Json(201, json!({ "codice": tx(app, |c| types::save(c, None, &b))? }))) }
        ("PUT", ["types", k]) => { let b = r.json()?; ok(json!({ "codice": tx(app, |c| types::save(c, Some(k), &b))? })) }
        ("DELETE", ["types", k]) => { copies::make(app, &app.db(), "eliminazione")?; tx(app, |c| types::delete(c, k, r.q("sposta")))?; ok(json!({})) }
        ("GET", ["fields"]) => ok(json!({ "items": fields::list(&app.db())? })),
        ("POST", ["fields"]) => { let b = r.json()?; Ok(Reply::Json(201, json!({ "id": tx(app, |c| fields::save(c, None, &b))? }))) }
        ("PUT", ["fields", "order"]) => { let b = r.json()?; tx(app, |c| fields::order(c, &list_of(&b, "ids")))?; ok(json!({})) }
        ("PUT", ["fields", id]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| fields::save(c, Some(id), &b))?; ok(json!({})) }
        ("DELETE", ["fields", id]) => { let id = num(id)?; copies::make(app, &app.db(), "eliminazione")?; tx(app, |c| fields::delete(c, id))?; ok(json!({})) }
        ("GET", ["tags"]) => ok(tags::list(&app.db(), r.q("q"))?),
        ("GET", ["tags", id]) => ok(tags::one(&app.db(), num(id)?)?),
        ("POST", ["tags"]) => { let b = r.json()?; Ok(Reply::Json(201, json!({ "id": tx(app, |c| tags::save(c, None, &b))? }))) }
        ("POST", ["tags", "merge"]) => { let b = r.json()?; let keep = b["tieni"].as_i64().ok_or_else(not_found)?; copies::make(app, &app.db(), "unione")?; tx(app, |c| tags::merge(c, keep, &list_of(&b, "altri")))?; ok(json!({ "id": keep })) }
        ("PUT", ["tags", id]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| tags::save(c, Some(id), &b))?; ok(json!({ "id": id })) }
        ("DELETE", ["tags", id]) => { let id = num(id)?; copies::make(app, &app.db(), "eliminazione")?; tx(app, |c| tags::delete(c, id))?; ok(json!({})) }
        ("PUT", ["books", id, "tags"]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| story::around(c, id, || tags::set(c, id, &b["tag"])))?; let now = tags::of(&app.db(), id)?; ok(told(app, json!({ "tag": now }))) }
        // ---- files kept with an item
        ("POST", ["books", id, "attachments"]) => Ok(Reply::Json(201, attachments::add(app, num(id)?, r.q("nome"), &r.body)?)),
        ("GET", ["attachments", id]) => { let (name, bytes) = attachments::read(app, num(id)?)?; Ok(Reply::File { name, mime: "application/octet-stream".into(), bytes }) }
        ("PUT", ["attachments", id]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| attachments::rename(c, id, b["nome"].as_str().unwrap_or("")))?; ok(json!({})) }
        ("DELETE", ["attachments", id]) => {
            let f = attachments::one(&app.db(), num(id)?)?;
            tx(app, |c| diary::drop_row(c, "allegati", f["id"].as_i64().unwrap_or(0)))?;
            drop_covers(app, &[&f["file"]]);
            ok(json!({}))
        }
        // ---- the single copies ("copies" are the ones of the whole library)
        ("POST", ["books", id, "exemplars"]) => { let (id, b) = (num(id)?, r.json()?); Ok(Reply::Json(201, json!({ "id": tx(app, |c| exemplars::add(c, id, &b))? }))) }
        ("PUT", ["exemplars", id]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| exemplars::edit(c, id, &b))?; ok(json!({})) }
        ("DELETE", ["exemplars", id]) => { let id = num(id)?; tx(app, |c| exemplars::delete(c, id))?; ok(json!({})) }

        // ---- collections and series
        ("GET", ["collections"]) => ok(collections::list(&app.db(), r.q("pubblici") == "1")?),
        ("POST", ["collections"]) => { let b = r.json()?; Ok(Reply::Json(201, json!({ "id": tx(app, |c| { let (i, l) = (collections::save(c, None, &b)?, list_of(&b, "libri")); if !l.is_empty() { collections::put(c, i, &l)?; } Ok(i) })? }))) }
        ("PUT", ["collections", "order"]) => { let b = r.json()?; tx(app, |c| collections::order(c, &list_of(&b, "ids")))?; ok(json!({})) }
        ("GET", ["collections", id]) => ok(collections::get(&app.db(), num(id)?)?),
        ("PUT", ["collections", id]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| collections::save(c, Some(id), &b))?; ok(json!({})) }
        ("DELETE", ["collections", id]) => { let id = num(id)?; tx(app, |c| collections::delete(c, id))?; ok(json!({})) }
        ("POST", ["collections", id, "books"]) => { let (id, b) = (num(id)?, r.json()?); ok(json!({ "aggiunti": tx(app, |c| collections::put(c, id, &list_of(&b, "ids")))? })) }
        ("POST", ["collections", id, "fix"]) => { let id = num(id)?; ok(json!({ "libri": tx(app, |c| collections::fix(c, id))? })) }
        ("PUT", ["collections", id, "order"]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| collections::arrange(c, id, &list_of(&b, "ids")))?; ok(json!({})) }
        ("PUT", ["collections", id, "books", x]) => { let (id, x, b) = (num(id)?, num(x)?, r.json()?); tx(app, |c| collections::note(c, id, x, &b))?; ok(json!({})) }
        ("DELETE", ["collections", id, "books", x]) => { let (id, x) = (num(id)?, num(x)?); tx(app, |c| collections::take(c, id, &[x]))?; ok(json!({})) }
        ("PUT", ["books", id, "collections"]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| collections::of_book(c, id, &list_of(&b, "ids")))?; ok(json!({})) }
        ("GET", ["series", "tree"]) => ok(json!({ "items": if r.q("tutte") == "1" { collections::every_series(&app.db())? } else { collections::series(&app.db(), None)? } })),
        ("PUT", ["series", "order"]) => { let b = r.json()?; tx(app, |c| collections::order_series(c, &list_of(&b, "ids")))?; ok(json!({})) }
        ("POST", ["series", id, "index"]) => ok(crate::series_index::search(app, num(id)?, &r.json()?)?),
        ("PUT", ["series", id, "index"]) => ok(tx(app, |c| crate::series_index::apply(c, num(id)?, &r.json()?))?),
        ("GET", ["series", id, "inside"]) => ok(collections::one_series(&app.db(), num(id)?)?),
        ("PUT", ["series", id, "numbers"]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| collections::renumber(c, id, b["numeri"].as_array().map(Vec::as_slice).unwrap_or_default()))?; ok(json!({})) }
        ("POST", ["series", id, "books"]) => { let (id, b) = (num(id)?, r.json()?); ok(json!({ "aggiunti": tx(app, |c| collections::assign(c, id, &list_of(&b, "ids"), b["da"].as_i64()))? })) }
        ("POST", ["series", id, "wishes"]) => { let (id, b) = (num(id)?, r.json()?); ok(json!({ "ids": tx(app, |c| collections::wish(c, id, &list_of(&b, "numeri")))? })) }
        ("PUT", ["series", id, "books", x]) => { let (id, x, b) = (num(id)?, num(x)?, r.json()?); tx(app, |c| collections::number(c, id, x, Some(b["numero_serie"].as_str().unwrap_or(""))))?; ok(json!({})) }
        ("DELETE", ["series", id, "books", x]) => { let (id, x) = (num(id)?, num(x)?); tx(app, |c| collections::number(c, id, x, None))?; ok(json!({})) }

        // ---- loans
        ("GET", ["loans"]) => ok(loans::list(&app.db(), r)?),
        ("GET", ["loans", "calendar"]) => ok(loans::calendar(&app.db(), r.q("mese"))?),
        ("GET", ["loans", "receipt"]) => loans::receipt(&app.db(), &r.q("ids").split(',').filter_map(|i| i.parse().ok()).collect::<Vec<_>>()),
        ("POST", ["loans", "renew"]) => { let b = r.json()?; ok(tx(app, |c| loans::renew(c, &list_of(&b, "ids"), &b))?) }
        ("POST", ["loans", "reminded"]) => { let b = r.json()?; tx(app, |c| loans::reminded(c, &list_of(&b, "ids")))?; ok(json!({})) }
        ("GET", ["bookings"]) => ok(loans::waiting(&app.db(), r)?),
        ("POST", ["bookings"]) => { let b = r.json()?; Ok(Reply::Json(201, json!({ "id": tx(app, |c| loans::book(c, &b))? }))) }
        ("PUT", ["bookings", "order"]) => { let b = r.json()?; tx(app, |c| loans::queue(c, &list_of(&b, "ids")))?; ok(json!({})) }
        ("PUT", ["bookings", id]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| loans::book_edit(c, id, &b))?; ok(json!({})) }
        ("DELETE", ["bookings", id]) => { let id = num(id)?; tx(app, |c| loans::unbook(c, id))?; ok(json!({})) }
        ("GET", ["borrowed"]) => ok(loans::borrowed(&app.db(), r)?),
        // what there is to say: the clock is read here and nowhere below
        ("GET", ["notices"]) => ok(crate::notices::list(&app.db(), chrono::Local::now().naive_local())?),
        ("POST", ["notices", "seen"]) => { let b = r.json()?; ok(tx(app, |c| crate::notices::seen(c, chrono::Local::now().naive_local(), &b))?) }
        // for the window alone: what the system has to be told, and then what it took
        ("POST", ["notices", "due"]) => ok(crate::notices::due(&app.db(), chrono::Local::now().naive_local())?),
        ("POST", ["notices", "sent"]) => { let b = r.json()?; ok(tx(app, |c| crate::notices::sent(c, chrono::Local::now().naive_local(), &b))?) }
        ("POST", ["borrowed"]) => { let b = r.json()?; Ok(Reply::Json(201, json!({ "id": tx(app, |c| loans::borrow(c, None, &b))? }))) }
        ("PUT", ["borrowed", id]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| loans::borrow(c, Some(id), &b))?; ok(json!({})) }
        ("DELETE", ["borrowed", id]) => { let id = num(id)?; tx(app, |c| diary::drop_row(c, "presi", id))?; ok(json!({})) }
        ("GET", ["loans", "people"]) => ok(json!({ "items": catalog::rows(&app.db(), "SELECT p.id, p.nome AS persona, CASE WHEN instr(p.contatti, char(10)) > 0 THEN substr(p.contatti, 1, instr(p.contatti, char(10)) - 1) ELSE p.contatti END AS contatto FROM persone p ORDER BY (SELECT max(id) FROM prestiti WHERE persona_id = p.id) DESC, in_ordine(p.nome)", &[])? })),
        ("POST", ["loans"]) => {
            let b = r.json()?;
            Ok(Reply::Json(201, json!({ "id": tx(app, |c| catalog::lend(c, &b))? })))
        }
        ("PUT", ["loans", id]) => {
            let (id, b) = (num(id)?, r.json()?);
            tx(app, |c| catalog::loan_edit(c, id, &b))?;
            ok(json!({}))
        }
        ("POST", ["loans", id, "return"]) => {
            let b = r.json()?;
            // who was waiting for it is told at once
            ok(json!({ "attesa": tx(app, |c| { let id = num(id)?; catalog::give_back(c, id, &b)?; loans::next(c, diary::one(c, "prestiti", id)?["libro_id"].as_i64().unwrap_or(0)) })? }))
        }
        ("POST", ["loans", id, "reopen"]) => { let id = num(id)?; tx(app, |c| desk::reopen(c, id))?; ok(json!({})) }
        ("DELETE", ["loans", id]) => {
            tx(app, |c| loans::delete(c, num(id)?))?;
            ok(json!({}))
        }
        ("GET", ["loans", id]) => ok(loans::one(&app.db(), num(id)?)?),
        ("DELETE", ["loans", id, "renewals"]) => { let id = num(id)?; tx(app, |c| loans::unrenew(c, id))?; ok(json!({})) }
        // ---- people
        ("GET", ["people"]) => ok(people::list(&app.db(), r)?),
        ("POST", ["people"]) => { let b = r.json()?; let id = tx(app, |c| people::save(c, None, &b))?; Ok(Reply::Json(201, people::get(&app.db(), id)?)) }
        ("POST", ["people", "merge"]) => {
            let b = r.json()?;
            copies::make(app, &app.db(), "unione")?;
            let keep = b["tieni"].as_i64().ok_or_else(not_found)?;
            let gone = tx(app, |c| people::merge(c, keep, &list_of(&b, "altri")))?;
            drop_covers(app, &gone.iter().collect::<Vec<_>>());
            ok(people::get(&app.db(), keep)?)
        }
        ("GET", ["people", id]) => ok(people::get(&app.db(), num(id)?)?),
        ("PUT", ["people", id]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| people::save(c, Some(id), &b))?; ok(people::get(&app.db(), id)?) }
        ("DELETE", ["people", id]) => {
            let id = num(id)?;
            copies::make(app, &app.db(), "eliminazione")?;
            let gone = tx(app, |c| people::delete(c, id))?;
            drop_covers(app, &[&gone]);
            ok(json!({}))
        }
        ("GET", ["people", id, "link"]) => ok(borrow::link(app, num(id)?)?),
        ("POST", ["people", id, "link"]) => ok(borrow::make(app, num(id)?, &r.json()?)?),
        ("DELETE", ["people", id, "link"]) => ok(borrow::close(app, num(id)?)?),
        ("GET", ["requests"]) => ok(borrow::waiting(&app.db())?),
        ("PUT", ["requests", id]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| borrow::answer(c, id, &b))?; ok(json!({})) }
        ("POST", ["people", id, "photo"]) => { let id = num(id)?; let old = people::face(app, id, &r.body)?; drop_covers(app, &[&old]); ok(people::get(&app.db(), id)?) }
        ("DELETE", ["people", id, "photo"]) => {
            let id = num(id)?;
            let old = people::get(&app.db(), id)?["foto"].clone();
            app.db().execute("UPDATE persone SET foto = NULL WHERE id = ?", [id])?;
            drop_covers(app, &[&old]);
            ok(json!({}))
        }
        // ---- by scanning
        ("GET", ["codes"]) => ok(desk::leads(&app.db(), r.q("c"))?),
        ("POST", ["desk"]) => { let b = r.json()?; ok(tx(app, |c| desk::desk(c, &b))?) }
        ("POST", ["moves"]) => { let b = r.json()?; ok(tx(app, |c| { let mut v = desk::shelve(c, &b)?; crate::moving::moved(c, &mut v)?; Ok(v) })?) }
        ("POST", ["moves", "undo"]) => { let b = r.json()?; ok(tx(app, |c| { let v = desk::back(c, b["mosse"].as_array().map(Vec::as_slice).unwrap_or_default())?; crate::moving::settle(c)?; Ok(v) })?) }
        // ---- figures, files, settings
        ("GET", ["stats"]) => {
            use chrono::Datelike;
            ok(catalog::stats(&app.db(), r.q("anno").parse().unwrap_or_else(|_| chrono::Local::now().year()))?)
        }
        ("GET", ["stats", "review"]) => ok(figures::review(&app.db(), r)?),
        ("GET", ["stats", "collection"]) => ok(figures::collection(&app.db(), r)?),
        ("GET", ["stats", "loans"]) => ok(figures::lending(&app.db(), r)?),
        ("GET", ["export", "stats"]) => figures::export(&app.db(), r),
        ("GET", ["stats", "reading"]) => {
            use chrono::Datelike;
            ok(reading::figures(&app.db(), r.q("anno").parse().unwrap_or_else(|_| chrono::Local::now().year()))?)
        }
        ("GET", ["browse"]) => ok(crate::browse::summary(&app.db())?),
        ("PUT", ["browse"]) => ok(tx(app, |c| crate::browse::change(c, &r.json()?))?),
        ("GET", ["browse", "discover"]) => ok(crate::browse::discover(&app.db())?),
        ("GET", ["browse", "quotes"]) => ok(crate::browse::quotes(&app.db(), r.q("q"), r.q("conta") == "1")?),
        ("GET", ["parts"]) => { let c = app.db(); ok(json!({ "raccolte": c.query_row("SELECT (SELECT count(*) FROM raccolte) + (SELECT count(*) FROM collane)", [], |r| r.get::<_, i64>(0))?, "collane": c.query_row("SELECT count(*) FROM collane", [], |r| r.get::<_, i64>(0))?, "archivi": archives::count(&c)?, "emeroteca": crate::emeroteca::count(&c)?, "autori": c.query_row("SELECT EXISTS (SELECT 1 FROM libri_autori j JOIN libri l ON l.id = j.libro_id WHERE l.deleted_at IS NULL)", [], |r| r.get::<_, i64>(0))?, "editori": c.query_row("SELECT EXISTS (SELECT 1 FROM libri_editori j JOIN libri l ON l.id = j.libro_id WHERE l.deleted_at IS NULL)", [], |r| r.get::<_, i64>(0))?, "generi": c.query_row("SELECT EXISTS (SELECT 1 FROM libri WHERE deleted_at IS NULL AND genere_id IS NOT NULL)", [], |r| r.get::<_, i64>(0))? })) },
        // ---- archives
        ("POST", ["archives", "import"]) => {
            let dry = r.q("esegui") != "1";
            if !dry { copies::make(app, &app.db(), "importazione")?; }
            ok(tx(app, |c| archive_xml::import(c, &r.body, dry))?)
        }
        ("GET", ["archives", "export"]) => {
            let ids: Vec<i64> = r.q("ids").split(',').filter_map(|i| i.parse().ok()).collect();
            let (name, mime, bytes) = archive_xml::export(&app.db(), &ids, r.q("formato"))?;
            Ok(Reply::File { name, mime: mime.into(), bytes })
        }
        ("PUT", ["archives", "units", "order"]) => { let b = r.json()?; tx(app, |c| archives::order(c, "archivio_unita", &list_of(&b, "ids")))?; ok(json!({})) }
        ("PUT", ["archives", "files", "order"]) => { let b = r.json()?; tx(app, |c| archives::order(c, "archivio_file", &list_of(&b, "ids")))?; ok(json!({})) }
        ("GET", ["archives", "files", id]) => { let (name, mime, bytes) = archives::read(app, num(id)?)?; Ok(Reply::File { name, mime, bytes }) }
        ("PUT", ["archives", "files", id]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| archives::rename(c, id, b["nome"].as_str().unwrap_or("")))?; ok(json!({})) }
        ("DELETE", ["archives", "files", id]) => {
            let f = archives::file(&app.db(), num(id)?)?;
            tx(app, |c| diary::drop_row(c, "archivio_file", f["id"].as_i64().unwrap_or(0)))?;
            drop_covers(app, &[&f["file"]]);
            ok(json!({}))
        }
        ("POST", ["archives", "units", id, "files"]) => Ok(Reply::Json(201, archives::attach(app, num(id)?, r.q("nome"), &r.body)?)),
        ("GET", ["archives", "units", id, "under"]) => ok(json!({ "n": archives::under(&app.db(), num(id)?)? })),
        ("POST", ["archives", "relations"]) => { let b = r.json()?; Ok(Reply::Json(201, json!({ "id": tx(app, |c| archives::relate(c, &b))? }))) }
        ("DELETE", ["archives", "relations", id]) => { let id = num(id)?; tx(app, |c| archives::unrelate(c, id))?; ok(json!({})) }
        ("GET", ["archives", k]) => ok(archives::list(&app.db(), archives::kind(k)?, r)?),
        ("POST", ["archives", k]) => { let (k, b) = (archives::kind(k)?, r.json()?); Ok(Reply::Json(201, json!({ "id": tx(app, |c| archives::save(c, k, None, &b))? }))) }
        ("GET", ["archives", k, id]) => ok(archives::get(&app.db(), archives::kind(k)?, num(id)?, r.q("pubblici") == "1")?),
        ("PUT", ["archives", k, id]) => { let (k, id, b) = (archives::kind(k)?, num(id)?, r.json()?); tx(app, |c| archives::save(c, k, Some(id), &b))?; ok(json!({ "id": id })) }
        ("DELETE", ["archives", k, id]) => {
            let (k, id) = (archives::kind(k)?, num(id)?);
            copies::make(app, &app.db(), "eliminazione")?;
            let gone = tx(app, |c| archives::delete(c, k, id))?;
            drop_covers(app, &gone.iter().collect::<Vec<_>>());
            ok(json!({}))
        }
        ("GET", ["overview"]) => ok(catalog::overview(&app.db(), r)?),
        ("GET", ["overview", kind]) => ok(catalog::facet(&app.db(), kind, r)?),
        ("GET", ["labels"]) => labels::pdf(app, r),
        ("GET", ["labels", "shapes"]) => ok(json!({ "items": labels::SHAPES.iter().map(|s| json!({ "misura": s.0, "larghezza": s.1, "altezza": s.2, "foglio": s.3.map(|f| f.0 * f.1) })).collect::<Vec<_>>() })),
        ("GET", ["export", "loans"]) => if r.q("formato") == "ics" { loans::ics(&app.db()) } else { history::export(&app.db(), r) },
        // ---- to be read or printed
        ("GET", ["friends"]) => ok(crate::friends::list(app)?),
        ("POST", ["friends"]) => ok(crate::friends::add(app, &r.json()?)?),
        ("GET", ["friends", "search"]) => ok(crate::friends::search(app, r)?),
        ("GET", ["friends", id]) => ok(crate::friends::state(app, num(id)?)?),
        ("DELETE", ["friends", id]) => ok(crate::friends::remove(app, num(id)?)?),
        ("POST", ["friends", id, "ask"]) => ok(crate::friends::borrow(app, num(id)?, &r.json()?)?),
        ("GET", ["jellyfin"]) => ok(crate::jellyfin::state(app)?),
        ("PUT", ["jellyfin"]) => ok(crate::jellyfin::connect(app, &r.json()?)?),
        ("DELETE", ["jellyfin"]) => ok(crate::jellyfin::forget(app)?),
        ("GET", ["jellyfin", "matches"]) => ok(crate::jellyfin::matches(app)?),
        ("POST", ["jellyfin", "links"]) => ok(crate::jellyfin::link(app, &r.json()?)?),
        ("GET", ["mastodon"]) => ok(crate::mastodon::state(app)?),
        ("PUT", ["mastodon"]) => ok(crate::mastodon::connect(app, &r.json()?)?),
        ("PUT", ["mastodon", "options"]) => ok(crate::mastodon::prefer(app, &r.json()?)?),
        ("DELETE", ["mastodon"]) => ok(crate::mastodon::forget(app)?),
        ("POST", ["mastodon", "posts"]) => ok(crate::mastodon::publish(app, &r.json()?)?),
        ("GET", ["site"]) => ok(crate::site::state(app)?),
        ("PUT", ["site"]) => ok(crate::site::choose(app, &r.json()?)?),
        ("POST", ["site"]) => ok(crate::site::write(app, &r.json()?)?),
        ("GET", ["pocket"]) => crate::pocket::page(app),
        ("GET", ["export", "page"]) => print::page(app, r),
        ("GET", ["export", "pdf"]) => print::pdf(app, r),
        ("POST", ["export", "markdown"]) => ok(crate::markdown::export(app, &r.json()?)?),
        // ---- the whole library as JSON
        ("GET", ["export", "json"]) => whole::export(app, r.q("immagini") == "1"),
        ("POST", ["import", "json"]) => ok(whole::import(app, &r.body, r.q("esegui") == "1")?),
        ("GET", ["export", "extension"]) => crate::extensions::write(&app.db(), r),
        ("GET", ["export"]) => exchange::export(app, &app.db(), r),
        ("POST", ["import"]) => {
            let (c, really) = (app.db(), r.q("esegui") == "1");
            if really { copies::make(app, &c, "importazione")?; }
            ok(exchange::import_as(&c, &r.body, &exchange::Families::from(r), really, r.q("estensione"))?)
        }
        ("GET", ["backup"]) => {
            let tmp = copies::Temp(app.dir.join("copia-intera.tmp"));
            let found = exchange::backup_sealed(app, &tmp.0, r.q("digitali") == "1", None)?;
            let name = format!("pinakes-backup-{}.zip", catalog::today());
            copies::by_hand(app, &name, &found)?;
            let bytes = std::fs::read(&tmp.0)?;
            Ok(Reply::File { name, mime: "application/zip".into(), bytes })
        }
        // the same, sealed with a passphrase: it travels in what is sent and never in an address
        ("POST", ["backup"]) => {
            let b = r.json()?;
            let word = b["parola"].as_str().unwrap_or("");
            let tmp = copies::Temp(app.dir.join("copia-intera.tmp"));
            let found = exchange::backup_sealed(app, &tmp.0, b["digitali"] == true, Some(word))?;
            let name = format!("pinakes-backup-{}.zip{}", catalog::today(), if word.is_empty() { "" } else { crate::sealed::END });
            copies::by_hand(app, &name, &found)?;
            let bytes = std::fs::read(&tmp.0)?;
            Ok(Reply::File { name, mime: if word.is_empty() { "application/zip" } else { "application/octet-stream" }.into(), bytes })
        }
        // `prova`: nothing is replaced, the copy is opened as a restore would and what it holds is said. The passphrase is taken as it was typed
        ("POST", ["restore"]) => ok(exchange::restore_sent(app, &r.body, r.query.get("parola").map(String::as_str), r.q("prova") == "1")?),
        // ---- the copies the program makes by itself
        // ---- extensions
        ("GET", ["extensions"]) => ok(crate::extensions::list(&app.db())?),
        ("GET", ["extensions", "ways"]) => ok(crate::extensions::ways(&app.db())?),
        ("POST", ["extensions", "look"]) => ok(crate::extensions::look(&app.db(), &r.body)?),
        ("POST", ["extensions"]) => ok(tx(app, |c| crate::extensions::install(c, &r.json()?))?),
        ("PUT", ["extensions", id]) => ok(tx(app, |c| crate::extensions::change(c, id, &r.json()?))?),
        ("DELETE", ["extensions", id]) => { tx(app, |c| crate::extensions::delete(c, id))?; ok(json!({})) }
        ("POST", ["extensions", id, "test"]) => ok(crate::extensions::attempt(app, &*web(app)?, id, &r.json()?)?),
        // the sentences of a language added: the pages have the others with them
        ("GET", ["words"]) => { let c = app.db(); let l = db::setting(&c, "lingua")?.unwrap_or_default(); if crate::words::LANGS.contains(&l.as_str()) || !crate::extensions::language(&c, &l)? { return Err(Error::new(404, "Elemento non trovato.")); } ok(json!(crate::extensions::sentences(&c, &l)?)) }
        ("GET", ["copies"]) => ok(copies::list(app)),
        ("POST", ["copies", "restore"]) => ok(copies::restore(app, r.json()?["nome"].as_str().unwrap_or(""))?),
        ("POST", ["copies", "external"]) => ok(copies::external(app, r.json()?["ora"] == true)?),
        ("GET", ["copies", "health"]) => ok(copies::health(&app.db())?),
        ("POST", ["copies", "verify"]) => { let b = r.json()?; ok(copies::verify(app, b["nome"].as_str(), b["parola"].as_str())?) }
        ("PUT", ["copies", "secret"]) => ok(copies::seal_with(app, r.json()?["parola"].as_str().unwrap_or(""))?),
        ("GET", ["settings"]) => {
            let mut v = settings(&app.db())?;
            v["versione"] = json!(env!("CARGO_PKG_VERSION"));
            v["ultima_copia_esterna"] = json!(db::setting(&app.db(), "ultima_copia_esterna")?);
            v["cartella"] = json!(app.dir.display().to_string());
            v["colori"] = crate::extensions::colours(&app.db())?;
            v["lingue"] = json!(crate::extensions::languages(&app.db())?);
            ok(v)
        }
        ("PUT", ["settings"]) => {
            let b = r.json()?;
            tx(app, |c| {
                for (k, v) in b.as_object().into_iter().flatten().filter(|(k, _)| SETTINGS.contains(&k.as_str())) {
                    let v = v.as_str().map(crate::text::trim).unwrap_or("");
                    if k == "librarything_key" {
                        if v == crate::librarything::MASK { continue; }
                        if v.len() > 256 || !v.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)) {
                            return Err(Error::new(422, "Valore non valido.").with(json!({ "field": k })));
                        }
                    }
                    if k == "lingua" && !crate::extensions::language(c, v)? || !look_ok(k, v) || !crate::notices::valid(k, v) || !crate::budget::valid(k, v) || !crate::lock::valid(k, v) || matches!(k.as_str(), "indici_automatici" | "completa_automatico" | "metadati_automatici" | releases::AUTO | crate::fulltext::SETTING) && !matches!(v, "0" | "1" | "") {
                        return Err(Error::new(422, "Valore non valido.").with(json!({ "field": k })));
                    }
                    if k == "custom_url" && !v.is_empty() && !scrape::custom_url_ok(v) {
                        return Err(Error::new(422, if v.trim().starts_with("https://") { "Serve un indirizzo pubblico, senza porta né password." } else { "L'indirizzo deve iniziare con https://" }).with(json!({ "field": k })));
                    }
                    if k == "custom_timeout" && !v.is_empty() && !v.parse::<u64>().is_ok_and(|n| (5..=60).contains(&n)) {
                        return Err(Error::new(422, "L'attesa va da 5 a 60 secondi.").with(json!({ "field": k })));
                    }
                    // written to by itself, so it must be a folder that is there, and not the one of the library
                    if (k == "cartella_copie" || k == crate::markdown::FOLDER) && !v.is_empty() && !crate::markdown::good_folder(app, v) {
                        return Err(Error::new(422, "Scegli una cartella che esiste, fuori da quella dei dati.").with(json!({ "field": k })));
                    }
                    // Saving a service or loan duration must not rebuild the search index.
                    if k == "lingua" && db::setting(c, k)?.as_deref() == Some(v) { continue; }
                    db::set_setting(c, &fill::setting(c, k)?, &if k == services::OFF { services::clean(v) } else { v.to_string() })?;
                    if k == "lingua" {
                        db::seed_genres(c, v)?;
                        // each language has its alphabet
                        c.prepare("SELECT id FROM libri")?.query_map([], |r| r.get(0))?.collect::<Result<Vec<i64>, _>>()?.into_iter().try_for_each(|i| catalog::reindex(c, i))?;
                        // the box of a move says where it goes in words, and they are written down
                        crate::moving::tell(c)?;
                    }
                }
                Ok(())
            })?;
            ok(settings(&app.db())?)
        }
        ("GET", ["settings", id]) if services::ALL.iter().any(|s| s.id == *id && s.key.is_some())
            && services::is_off(&db::setting(&app.db(), services::OFF)?.unwrap_or_default(), id) => ok(json!({ "stato": "spento" })),
        ("GET", ["settings", "librarything"]) => ok(crate::librarything::query(app, "test", &Value::Null)?),
        ("POST", ["librarything", action]) => ok(crate::librarything::query(app, action, &r.json()?)?),
        ("GET", ["settings", "discogs"]) => {
            let k = keys(app)?;
            ok(json!({ "stato": k.discogs.map_or("assente", |t| items::token_state(&*app.web, &t)) }))
        }
        ("GET", ["settings", "tmdb"]) => ok(json!({ "stato": keys(app)?.tmdb.map_or("assente", |t| tmdb::state(&*app.web, &t)) })),
        ("GET", ["settings", "comicvine"]) => ok(json!({ "stato": keys(app)?.comicvine.map_or("assente", |t| comicvine::state(&*app.web, &t)) })),
        ("GET", ["settings", "bgg"]) => ok(json!({ "stato": keys(app)?.bgg.map_or("assente", |t| crate::bgg::state(&*app.web, &t)) })),
        ("GET", ["settings", "omdb"]) => ok(json!({ "stato": keys(app)?.omdb.map_or("assente", |t| services::omdb_state(&*app.web, &t)) })),
        ("GET", ["settings", "europeana"]) => ok(json!({ "stato": keys(app)?.europeana.map_or("assente", |t| europeana::state(&*app.web, &t)) })),
        ("GET", ["services"]) => {
            let off = db::setting(&app.db(), services::OFF)?.unwrap_or_default();
            ok(json!({ "items": services::ALL.iter().map(|s| json!({ "id": s.id, "attivo": !services::is_off(&off, s.id), "chiave": s.key })).collect::<Vec<_>>() }))
        }
        ("GET", ["settings", "google"]) => {
            let k = keys(app)?;
            ok(json!({ "stato": k.google.map_or("assente", |t| scrape::google_state(&*app.web, &t)) }))
        }
        // tried with a book one has; if the server does not know it, with well-known ones
        ("GET", ["settings", "custom"]) => {
            let mine: Option<String> = app.db().query_row("SELECT coalesce(isbn13, isbn10) FROM libri WHERE deleted_at IS NULL AND coalesce(isbn13, isbn10) IS NOT NULL ORDER BY id DESC LIMIT 1", [], |r| r.get(0)).optional()?;
            let k = keys(app)?;
            let mut v = Value::Null;
            for code in mine.as_deref().into_iter().chain(["9788807900389", "9780306406157"]) {
                let now = scrape::custom_state(&*app.web, &k, code);
                let said = now["stato"].as_str().unwrap_or("").to_string();
                if v.is_null() || said == "ok" { v = now; }
                if !["sconosciuto", "strano"].contains(&said.as_str()) { break; }
            }
            ok(v)
        }
        ("GET", ["options"]) => {
            let c = app.db();
            ok(json!({ "lingue": lang::NATIVE, "media": types::list(&c)?.iter().map(|t| t["codice"].clone()).collect::<Vec<_>>(), "lingue_usate": catalog::rows(&c, "SELECT DISTINCT lingua AS nome FROM libri WHERE lingua <> '' AND deleted_at IS NULL ORDER BY 1", &[])? }))
        }
        ("GET", ["dewey"]) => {
            let l = db::setting(&app.db(), "lingua")?.unwrap_or_default();
            if r.query.contains_key("dentro") {
                return ok(json!({ "items": dewey::inside(r.q("dentro"), &l).iter().map(|e| json!({ "codice": e.code, "nome": e.name })).collect::<Vec<_>>() }));
            }
            ok(json!({ "items": dewey::search(r.q("q"), &l).iter().take(40).map(|e| json!({ "codice": e.code, "nome": e.name })).collect::<Vec<_>>() }))
        }
        ("GET", ["dewey", code]) => {
            let l = db::setting(&app.db(), "lingua")?.unwrap_or_default();
            if !dewey::is_valid(code) {
                return Err(Error::new(422, "Codice Dewey non valido."));
            }
            ok(json!({ "items": dewey::chain(code).iter().map(|c| json!({ "codice": c, "nome": dewey::name(c, &l) })).collect::<Vec<_>>() }))
        }
        // ---- order on the shelves
        ("GET", ["shelves", "fit"]) => ok(places::fit(&app.db(), r)?),
        ("GET", ["shelves", id, "room"]) => ok(places::room(&app.db(), num(id)?)?),
        ("PUT", ["shelves", id, "width"]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| places::widen(c, id, &b["larghezza_cm"]))?; ok(json!({})) }
        ("POST", ["shelves", id, "check"]) => ok(places::check(&app.db(), num(id)?, &r.json()?)?),
        ("PUT", ["shelves", id, "check"]) => { let (id, b) = (num(id)?, r.json()?); ok(tx(app, |c| places::conclude(c, id, &b))?) }
        ("GET", ["shelves", "suggest"]) => ok(json!({ "posizione": catalog::suggest_shelf(&app.db(), num(r.q("genere"))?)? })),
        ("PUT", ["shelves", "order"]) => {
            let b = r.json()?;
            tx(app, |c| {
                for (n, i) in b["ids"].as_array().into_iter().flatten().enumerate() {
                    c.execute("UPDATE main.posizioni SET ordine = ? WHERE id = ?", params![n as i64 + 1, i.as_i64()])?;
                }
                Ok(())
            })?;
            ok(json!({}))
        }
        ("PUT", ["shelves", id, "order"]) => {
            let b = r.json()?;
            let ids: Vec<i64> = b["ids"].as_array().into_iter().flatten().filter_map(|i| i.as_i64()).collect();
            tx(app, |c| catalog::arrange(c, num(id)?, &ids, b["per"].as_str().unwrap_or("")))?;
            ok(json!({}))
        }
        // ---- people, publishers, series, shelves, genres
        ("GET", ["genres", "groups"]) => {
            let c = app.db();
            ok(catalog::genre_groups(&c, &db::setting(&c, "lingua")?.unwrap_or_default())?)
        }
        ("POST", ["genres", "groups"]) => {
            let b = r.json()?;
            let wanted: Vec<&str> = b["gruppi"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect();
            ok(json!({ "aggiunti": tx(app, |c| catalog::genre_groups_add(c, &db::setting(c, "lingua")?.unwrap_or_default(), &wanted))? }))
        }
        // ---- who an author is
        ("GET", ["authors", id, "people"]) => {
            let a = catalog::entity_get(&app.db(), "authors", num(id)?)?;
            // under the name on the spine when nobody has the other
            for name in [&a["nome"], &a["pseudonimo"]].into_iter().filter_map(Value::as_str) {
                let items = authors::search(&*web(app)?, name, &keys(app)?.lingua)?;
                if !items.is_empty() { return ok(json!({ "items": items })); }
            }
            ok(json!({ "items": [] }))
        }
        ("GET", ["authors", id, "people", q]) => {
            catalog::entity_get(&app.db(), "authors", num(id)?)?;
            ok(authors::one(&*web(app)?, q, &keys(app)?.lingua)?)
        }
        ("PUT", ["authors", id]) => ok(save_author(app, num(id)?, r.json()?)?),
        ("POST" | "DELETE", [kind @ ("authors" | "publishers"), id, "photo"]) => {
            ok(name_image(app, kind, num(id)?, (m == "POST").then_some(&r.body))?)
        }
        (_, [kind, rest @ ..]) if KINDS.contains(kind) => match (m, rest) {
            ("GET", []) => ok(catalog::entities(&app.db(), kind, r.q("q"), r.q("solo") == "nome")?),
            ("POST", []) => {
                let b = r.json()?;
                let c = tx(app, |c| {
                    // adding an author who is already there gives back the same person
                    if *kind == "authors" && b["nome"].is_string() && !crate::text::trim(b["nome"].as_str().unwrap()).is_empty() {
                        let id = catalog::author_id(c, b["nome"].as_str().unwrap())?;
                        let mut rest = b.clone();
                        rest.as_object_mut().unwrap().remove("nome");
                        return catalog::entity_save(c, kind, Some(id), &rest);
                    }
                    catalog::entity_save(c, kind, None, &b)
                })?;
                Ok(Reply::Json(201, catalog::entity_get(&app.db(), kind, c)?))
            }
            ("POST", ["merge"]) => {
                let b = r.json()?;
                let others: Vec<i64> = b["altri"].as_array().into_iter().flatten().filter_map(|i| i.as_i64()).collect();
                let keep = b["tieni"].as_i64().ok_or_else(not_found)?;
                copies::make(app, &app.db(), "unione")?;
                tx(app, |c| catalog::entity_merge(c, kind, keep, &others))?;
                ok(catalog::entity_get(&app.db(), kind, keep)?)
            }
            // all of them or none, after one copy of the library
            ("POST", ["delete"]) => {
                let b = r.json()?;
                let ids: Vec<i64> = b["ids"].as_array().into_iter().flatten().filter_map(|i| i.as_i64()).collect();
                copies::make(app, &app.db(), "eliminazione")?;
                tx(app, |c| ids.iter().try_for_each(|i| catalog::entity_delete(c, kind, *i)))?;
                ok(json!({ "fatti": ids.len() }))
            }
            ("GET", [id]) => ok(catalog::entity_get(&app.db(), kind, num(id)?)?),
            ("PUT", [id]) => {
                let (id, b) = (num(id)?, r.json()?);
                if *kind == "series" { copies::make(app, &app.db(), "unione")?; }
                // a series renamed to another one's name is now that other one
                let id = tx(app, |c| catalog::entity_save(c, kind, Some(id), &b))?;
                ok(catalog::entity_get(&app.db(), kind, id)?)
            }
            ("DELETE", [id]) => {
                copies::make(app, &app.db(), "eliminazione")?;
                let id = num(id)?;
                // with all that is under it only when asked in so many words
                tx(app, |c| if *kind == "genres" && r.q("tutto") == "1" { catalog::genre_uproot(c, id) } else { catalog::entity_delete(c, kind, id) })?;
                ok(json!({}))
            }
            _ => Err(not_found()),
        },
        _ => Err(not_found()),
    }
}

/// The name and its image change independently. Never accept a file path from the form.
fn name_image(app: &App, kind: &str, id: i64, data: Option<&[u8]>) -> Res<Value> {
    let author = kind == "authors";
    let (field, prefix, ext) = if author { ("ritratto", "r", "jpg") } else { ("logo", "m", "png") };
    let old = catalog::entity_get(&app.db(), kind, id)?[field].clone();
    let name = if let Some(bytes) = data {
        if bytes.len() > 10 * 1024 * 1024 { return Err(Error::new(413, "L'immagine supera i 10 MB.")); }
        let bytes = if author { pictures::photo(bytes) } else { pictures::logo(bytes) }
            .ok_or_else(|| Error::new(422, "Il file non è un'immagine JPEG, PNG, GIF o WebP."))?;
        let name = format!("{prefix}{id}-{}.{ext}", chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default());
        let path = app.dir.join("copertine").join(&name);
        let mut file = std::fs::File::create_new(&path)?;
        if let Err(e) = std::io::Write::write_all(&mut file, &bytes) {
            drop(file);
            let _ = std::fs::remove_file(path);
            return Err(e.into());
        }
        Some(name)
    } else { None };
    let result = tx(app, |c| {
        let sql = if author {
            "UPDATE main.autori SET ritratto = ?1, ritratto_fonte = NULL, ritratto_licenza = NULL, ritratto_autore = NULL WHERE id = ?2 AND ritratto IS ?3"
        } else { "UPDATE main.editori SET logo = ?1 WHERE id = ?2 AND logo IS ?3" };
        if c.execute(sql, params![name, id, old.as_str()])? == 0 { return Err(Error::new(409, "La scheda è cambiata. Riaprila e riprova.")); }
        catalog::entity_get(c, kind, id)
    });
    if result.is_err() { drop_covers(app, &[&json!(name)]); } else { drop_covers(app, &[&old]); }
    result
}

/// Saves an author; with the address of a portrait, the picture comes first: without it nothing changes.
fn save_author(app: &App, id: i64, mut b: Value) -> Res<Value> {
    let old = catalog::entity_get(&app.db(), "authors", id)?;
    if let Some(url) = b["ritratto_url"].as_str().filter(|u| !u.is_empty()) {
        // the address is the one Wikimedia gave, not one somebody wrote
        let none = || Error::new(422, "Ritratto non trovato.");
        let bytes = pictures::photo(&scrape::cover(&*web(app)?, url).map_err(|e| if e.status == 422 { none() } else { e })?).ok_or_else(none)?;
        let name = format!("r{id}-{}.jpg", chrono::Utc::now().timestamp_micros());
        std::fs::write(app.dir.join("copertine").join(&name), bytes)?;
        b["ritratto"] = json!(name);
    }
    let new = if b["ritratto_url"].is_string() { b["ritratto"].clone() } else { Value::Null };
    if let Err(e) = tx(app, |c| catalog::entity_save(c, "authors", Some(id), &b)) { drop_covers(app, &[&new]); return Err(e); }
    let a = catalog::entity_get(&app.db(), "authors", id)?;
    if a["ritratto"] != old["ritratto"] { drop_covers(app, &[&old["ritratto"]]); }
    Ok(a)
}

/// What a pasted list holds, in its order.
fn codes(app: &App, text: &str) -> Res<Value> {
    const MOST: usize = 5000;
    if text.len() > 2 * 1024 * 1024 { return Err(Error::new(413, "Il testo è troppo lungo: incollane una parte alla volta.")); }
    let all = isbn::in_text(text, MOST + 1);
    if all.len() > MOST { return Err(Error::new(413, "Sono troppi codici insieme: incollane al massimo 5000.")); }
    let mut seen = std::collections::HashSet::new();
    let items = all.into_iter().map(|(written, code)| {
        let Some(c) = code else { return Ok(json!({ "scritto": written, "stato": "sbagliato" })) };
        // an ISBN-10 and its ISBN-13 are the same book
        let one = isbn::variants(&c).1.unwrap_or(c);
        if !seen.insert(one.clone()) { return Ok(json!({ "scritto": written, "codice": one, "stato": "ripetuto" })); }
        let mine = owned(app, &one)?;
        Ok(json!({ "scritto": written, "codice": one, "stato": if mine.is_null() { "nuovo" } else { "posseduto" }, "libro": mine }))
    }).collect::<Res<Vec<Value>>>()?;
    Ok(json!({ "items": items }))
}

/// The book already on the shelf for this ISBN, in either form.
pub(crate) fn owned(app: &App, i: &str) -> Res<Value> {
    let (a, b) = isbn::typed(i).map(|i| isbn::variants(&i)).unwrap_or_default();
    let c = app.db();
    let x = catalog::rows(&c, "SELECT id, titolo, is_desiderata FROM libri WHERE deleted_at IS NULL AND (isbn10 = ?1 OR isbn13 = ?2 OR ean = ?2) LIMIT 1", &[a, b.or_else(|| isbn::normalize_ean(i))].map(|v| v.map(rusqlite::types::Value::Text).unwrap_or(rusqlite::types::Value::Null)))?;
    Ok(x.into_iter().next().unwrap_or(Value::Null))
}
