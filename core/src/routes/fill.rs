//! A queue of missing texts and images, independent of general metadata enrichment.
use super::{code_of, keys, lookup, nameless, tx, web};
use crate::{
    authors, catalog, db, isbn, pictures, readers, scrape, services, text, App, Error, Res,
};
use rusqlite::{params, Connection};
use serde_json::{json, Value};

const AUTO: &str = "completa_automatico";
pub(super) fn setting(c: &Connection, k: &str) -> Res<String> {
    if k == AUTO || k == "metadati_automatici" {
        readers::mine(c, k)
    } else {
        Ok(k.to_owned())
    }
}

const BOOKS:&str="tipo_media IN ('libro','audiolibro','fumetto') OR tipo_media IN (SELECT codice FROM tipi WHERE di_serie=0 AND instr(mostra,'isbn')>0)";

pub(super) fn queue(c: &Connection) -> Res<Value> {
    // Use the reader's view. A recent general lookup does not prevent an explicit retry.
    let mut stmt=c.prepare(&format!("SELECT id, nullif(trim(descrizione), '') IS NULL, copertina IS NULL, is_desiderata
        FROM libri WHERE deleted_at IS NULL AND ({BOOKS}) AND (nullif(trim(descrizione),'') IS NULL OR copertina IS NULL)
        ORDER BY is_desiderata, id"))?;
    let items=stmt.query_map([],|r|Ok(json!({"id":r.get::<_,i64>(0)?, "descrizione":r.get::<_,bool>(1)?, "copertina":r.get::<_,bool>(2)?, "desiderio":r.get::<_,bool>(3)?})))?.collect::<Result<Vec<_>,_>>()?;
    Ok(json!({"items":items,"profilo":readers::mine(c,AUTO)?,"oggi":catalog::today()}))
}

pub(super) fn article(
    network: &dyn scrape::Fetch,
    title: &str,
    author: &str,
    lang: &str,
) -> Option<String> {
    if !re!(r"^[a-z]{2,3}$").is_match(lang) || author.trim().is_empty() || title.contains('|') {
        return None;
    }
    let entry = json!({"sitelinks":{format!("{lang}wiki"):{"title":title}}});
    let (intro, url) = authors::story(network, &entry, lang).ok()??;
    let plain = text::fold(&intro);
    let name = text::fold(author);
    let words: Vec<_> = plain.split(|c: char| !c.is_alphanumeric()).collect();
    let mut tokens = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .peekable();
    if tokens.peek().is_none() || !tokens.all(|w| words.contains(&w)) {
        return None;
    }
    Some(format!("{intro}\n\nWikipedia · CC BY-SA 4.0 · {url}"))
}

fn blank(v: &Value) -> bool {
    v.as_str().is_none_or(|s| s.trim().is_empty())
}

fn check(c: &Connection, body: &Value) -> Res<()> {
    let key = readers::mine(c, AUTO)?;
    if body["profilo"] != key
        || (body["automatico"] == true && db::setting(c, &key)?.as_deref() != Some("1"))
    {
        return Err(Error::new(409, "La scheda è cambiata. Riaprila e riprova."));
    }
    Ok(())
}

#[derive(Default)]
struct Media {
    description: String,
    source: String,
    picture: Option<Vec<u8>>,
    cover_source: String,
    ambiguous: bool,
    by_isbn: bool,
    unavailable: bool,
}

impl Media {
    fn download(&mut self, network: &dyn scrape::Fetch, url: &str) {
        if self.picture.is_some() || url.is_empty() {
            return;
        }
        match scrape::cover(network, url) {
            Ok(raw) if raw.len() <= 10 * 1024 * 1024 => {
                self.picture = pictures::figure(&raw);
                if self.picture.is_some() {
                    self.cover_source = url::Url::parse(url)
                        .ok()
                        .and_then(|u| u.host_str().map(String::from))
                        .unwrap_or_default();
                }
            }
            Err(e) if e.status >= 500 => self.unavailable = true,
            _ => {}
        }
    }
}

fn words(s: &str) -> Vec<String> {
    text::fold(s)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

// The illustration attached to a work can be from a translation or even a boxed set.
// Select the cover of a matching edition, never an ISBN guessed from a work's list.
fn edition_cover(
    network: &dyn scrape::Fetch,
    b: &Value,
    author: &str,
    lang: &str,
) -> Result<Option<i64>, String> {
    use crate::lang;
    let title = b["titolo"].as_str().unwrap_or("");
    let publisher = b["editori"][0]["nome"].as_str().unwrap_or("");
    let language = b["lingua"].as_str().unwrap_or("");
    let pref = if language.is_empty() {
        lang.to_owned()
    } else {
        lang::code(language)
    };
    let mut query = url::form_urlencoded::Serializer::new(String::new());
    query
        .append_pair("title", title)
        .append_pair("author", author);
    if !publisher.is_empty() {
        query.append_pair("publisher", publisher);
    }
    let url=format!("https://openlibrary.org/search.json?{}&fields=key,title,author_name,editions,editions.title,editions.cover_i,editions.publisher,editions.language,editions.isbn&limit=5&lang={}",query.finish(),scrape::enc(&pref));
    let Some(found) = scrape::get_json(network, &url, None)? else {
        return Ok(None);
    };
    let mut who = words(author);
    who.sort();
    let house = words(publisher);
    let mut candidates = std::collections::BTreeSet::new();
    let mut works = Vec::new();
    let matches_edition = |name: &Value, publishers: &Value, languages: &Value| {
        if words(name.as_str().unwrap_or("")) != words(title) {
            return false;
        }
        if !house.is_empty()
            && !publishers
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .any(|name| words(name).windows(house.len()).any(|x| x == house))
        {
            return false;
        }
        language.is_empty()
            || languages.as_array().is_none_or(|ls| {
                ls.is_empty()
                    || ls.iter().any(|entry| {
                        let code = entry
                            .as_str()
                            .or_else(|| entry["key"].as_str()?.rsplit('/').next())
                            .unwrap_or("");
                        lang::normalize(code) == language
                    })
            })
    };
    for row in found["docs"].as_array().into_iter().flatten().take(5) {
        let creator = row["author_name"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .any(|s| {
                let mut other = words(s);
                other.sort();
                !other.is_empty() && other == who
            });
        if !creator {
            continue;
        }
        if let Some(key) = row["key"]
            .as_str()
            .filter(|k| re!(r"\A/works/OL[0-9]{1,12}W\z").is_match(k))
        {
            works.push(key);
        }
        for ed in row["editions"]["docs"]
            .as_array()
            .into_iter()
            .flatten()
            .take(5)
        {
            if let Some(id) = ed["cover_i"].as_i64().filter(|n| *n > 0) {
                if matches_edition(&ed["title"], &ed["publisher"], &ed["language"]) {
                    candidates.insert(id);
                }
            }
        }
    }
    // Search returns only one edition per work. When that fails, require the local year too.
    if candidates.len() != 1 {
        if let Some(year) = b["anno_pubblicazione"].as_i64() {
            let mut exact = std::collections::BTreeSet::new();
            for key in works.into_iter().take(2) {
                let url = format!("https://openlibrary.org{key}/editions.json?limit=100");
                let Some(page) = scrape::get_json(network, &url, None)? else {
                    continue;
                };
                for ed in page["entries"].as_array().into_iter().flatten().take(100) {
                    let Some(id) = ed["covers"][0].as_i64().filter(|n| *n > 0) else {
                        continue;
                    };
                    let date = ed["publish_date"].as_str().unwrap_or("");
                    if date
                        .split(|c: char| !c.is_ascii_digit())
                        .any(|x| x.parse::<i64>() == Ok(year))
                        && matches_edition(&ed["title"], &ed["publishers"], &ed["languages"])
                    {
                        exact.insert(id);
                    }
                }
            }
            return Ok(if exact.len() == 1 {
                exact.pop_first()
            } else {
                None
            });
        }
    }
    Ok(if candidates.len() == 1 {
        candidates.pop_first()
    } else {
        None
    })
}

fn collect(app: &App, b: &Value, desc: bool, cover: bool) -> Res<Media> {
    let mut m = Media::default();
    let network = web(app)?;
    let network = &*network;
    let title = b["titolo"].as_str().unwrap_or("");
    let author = b["autori"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|a| a["ruolo"] == "principale")
        .and_then(|a| a["nome"].as_str())
        .unwrap_or("");
    let isbn = code_of(b).and_then(isbn::typed);
    // Title-only matches are not strong enough for an unattended change.
    if isbn.is_some() || (desc && !author.is_empty()) {
        match lookup(app, b, desc) {
            Ok(f) if f.sure && (!f.guessed || f.same) => {
                let found = &f.item["libro"];
                if desc {
                    m.description =
                        text::html_to_plain(found["descrizione"].as_str().unwrap_or(""));
                    m.source = f.item["fonte_descrizione"]
                        .as_str()
                        .or(f.item["fonti"][0].as_str())
                        .unwrap_or("")
                        .to_string();
                }
                if cover && !f.guessed && isbn.is_some() {
                    let mut seen = std::collections::BTreeSet::new();
                    for entry in std::iter::once(&found["copertina_url"])
                        .chain(f.item["copertine"].as_array().into_iter().flatten())
                        .take(9)
                    {
                        if let Some(url) = entry.as_str().or(entry["url"].as_str()) {
                            if seen.insert(url) {
                                m.download(network, url);
                            }
                            if m.picture.is_some() {
                                break;
                            }
                        }
                    }
                }
            }
            Ok(_) => m.ambiguous = true,
            Err(e) if e.status == 429 => return Err(e),
            Err(e) if e.status >= 500 => m.unavailable = true,
            Err(e) if !matches!(e.status, 404 | 422) => return Err(e),
            Err(_) => {}
        }
    } else if author.is_empty() {
        m.ambiguous = true;
    }
    if cover && m.picture.is_none() {
        if let Some(i) = &isbn {
            let code = isbn::variants(i).1.unwrap_or_else(|| i.clone());
            m.by_isbn = true;
            m.download(
                network,
                &format!("https://covers.openlibrary.org/b/isbn/{code}-L.jpg?default=false"),
            );
        }
    }
    let need_art = cover && m.picture.is_none() && isbn.is_none();
    if !nameless(b) && !author.is_empty() && need_art {
        match edition_cover(network, b, author, &keys(app)?.lingua) {
            Ok(Some(id)) => m.download(
                network,
                &format!("https://covers.openlibrary.org/b/id/{id}-L.jpg"),
            ),
            Ok(None) => m.ambiguous = true,
            Err(_) => m.unavailable = true,
        }
    }
    if !nameless(b) && !author.is_empty() && desc && m.description.is_empty() {
        match scrape::work_details(network, title, author) {
            Ok(w) if w.unique => {
                if !w.description.is_empty() {
                    m.description = w.description;
                    m.source = "Open Library".into();
                }
            }
            Ok(w) => m.ambiguous |= !w.description.is_empty(),
            Err(_) => m.unavailable = true,
        }
    }
    if desc && !nameless(b) && !author.is_empty() {
        let locale = keys(app)?.lingua;
        // A work synopsis may be in English even for an Italian edition.
        let english = m.source == "Open Library"
            && locale != "en"
            && words(&m.description)
                .iter()
                .filter(|w| {
                    matches!(
                        w.as_str(),
                        "the" | "this" | "with" | "of" | "and" | "from" | "was" | "book"
                    )
                })
                .take(3)
                .count()
                == 3;
        if m.description.is_empty() || english {
            if let Some(d) = article(network, title, author, &locale) {
                m.description = d;
                m.source = "Wikipedia".into();
            }
        }
    }
    Ok(m)
}

pub(super) fn one(app: &App, id: i64, body: &Value) -> Res<Value> {
    let (before, off) = {
        let c = app.db();
        check(&c, body)?;
        let b = catalog::get(&c, id)?;
        if !c.query_row(
            &format!("SELECT ({BOOKS}) FROM libri WHERE id=?"),
            [id],
            |r| r.get::<_, bool>(0),
        )? || (b["is_desiderata"] == 1 && body["desideri"] != true)
        {
            return Err(Error::new(422, "Valore non valido."));
        }
        (b, db::setting(&c, services::OFF)?)
    };
    let desc = body["descrizione"] == true && blank(&before["descrizione"]);
    let cover = body["copertina"] == true && before["copertina"].is_null();
    let data = if desc || cover {
        collect(app, &before, desc, cover)?
    } else {
        Media::default()
    };
    let mut created = None;
    let result = tx(app, |c| {
        check(c, body)?;
        let now = catalog::get(c, id)?;
        if db::setting(c, services::OFF)? != off
            || [
                "titolo",
                "autori",
                "editori",
                "anno_pubblicazione",
                "lingua",
                "isbn10",
                "isbn13",
                "ean",
                "tipo_media",
                "is_desiderata",
            ]
            .iter()
            .any(|k| now[*k] != before[*k])
        {
            return Err(Error::new(409, "La scheda è cambiata. Riaprila e riprova."));
        }
        let need_text = desc && blank(&now["descrizione"]);
        let need_cover = cover && now["copertina"].is_null();
        let added = need_text && !data.description.trim().is_empty();
        // the history of the item says which catalogue each of the two came from
        crate::story::found([Some(&data.source).filter(|_| added), Some(&data.cover_source).filter(|_| need_cover && data.picture.is_some())].into_iter().flatten().map(String::as_str));
        if added {
            catalog::save(c, Some(id), &json!({"descrizione":data.description}))?;
        }
        if let Some(bytes) = data.picture.as_ref().filter(|_| need_cover) {
            use std::io::Write;
            let name = format!("{id}-{}.jpg", chrono::Utc::now().timestamp_micros());
            let mut file = std::fs::File::create_new(app.dir.join("copertine").join(&name))?;
            created = Some(name.clone());
            file.write_all(bytes)?;
            if crate::story::around(c, id, || Ok(c.execute("UPDATE main.libri SET copertina=?, updated_at=datetime('now') WHERE id=? AND deleted_at IS NULL AND copertina IS NULL",params![name,id])?))?!=1{
                return Err(Error::new(409,"La scheda è cambiata. Riaprila e riprova."));
            }
        }
        Ok(
            json!({"id":id,"titolo":now["titolo"],"descrizione":added,"copertina":created.is_some(),
          "fonte_descrizione":data.source,"fonte_copertina":data.cover_source,"ambiguo":data.ambiguous,
          "incompleto":(need_text && !added)||(need_cover && created.is_none()),"attesa":if data.by_isbn{3100}else{1000},"errore":data.unavailable}),
        )
    });
    if result.is_err() {
        if let Some(name) = created {
            pictures::remove(app, &name);
        }
    }
    result
}
