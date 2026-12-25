//! Europeana, the heritage of the libraries and museums of Europe: old editions that have no ISBN above all.
//! It answers only to a key of one's own, and is asked last, when nobody else knows the book.
use crate::{isbn, lang, scrape::{enc, get_json, person, put, Fetch}, text};
use serde_json::{json, Map, Value};

type Book = Map<String, Value>;
const API: &str = "https://api.europeana.eu/record/v2/search.json";

/// The first word of a list that is a word: many values are only the address of a person or of a place.
fn first(v: &Value) -> &str {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str()).map(text::trim).find(|s| !s.is_empty() && !s.contains("://")).unwrap_or("")
}

fn ask(web: &dyn Fetch, query: &str, rows: u8, key: &str) -> Result<Vec<Value>, String> {
    // only what is written: a painting that shows a book is no book
    let v = get_json(web, &format!("{API}?query={}&qf=TYPE%3ATEXT&profile=rich&rows={rows}", enc(query)), Some(("?wskey", key))).map_err(|e| if e == "HTTP 401" { "europeana".into() } else { e })?;
    Ok(v.unwrap_or_default()["items"].as_array().cloned().unwrap_or_default())
}

fn book(x: &Value) -> Option<Book> {
    let mut b = Book::new();
    put(&mut b, "titolo", first(&x["title"]));
    for n in x["dcCreator"].as_array().into_iter().flatten().filter_map(|n| n.as_str()).filter(|n| !n.contains("://")).take(5) { person(&mut b, n, "principale"); }
    let house = text::normalize_scraped(first(&x["dcPublisher"]));
    if !house.is_empty() { b.insert("editori".into(), json!([house])); }
    if let Some(y) = first(&x["year"]).parse::<i64>().ok().filter(|y| (1000..=2999).contains(y)) { put(&mut b, "anno_pubblicazione", y); }
    put(&mut b, "descrizione", first(&x["dcDescription"]));
    put(&mut b, "lingua", lang::normalize(first(&x["dcLanguage"])));
    put(&mut b, "copertina_url", x["edmPreview"][0].as_str().unwrap_or(""));
    b.contains_key("titolo").then_some(b)
}

pub fn by_isbn(web: &dyn Fetch, i13: &str, key: &str) -> Result<Option<Book>, String> {
    // each library writes it in its own way
    let ways: Vec<String> = [Some(i13.to_string()), isbn::to10(i13)].into_iter().flatten().flat_map(|i| [format!("\"{i}\""), format!("\"ISBN {i}\""), format!("\"urn:isbn:{i}\"")]).collect();
    Ok(ask(web, &format!("proxy_dc_identifier:({})", ways.join(" OR ")), 1, key)?.first().and_then(book))
}

/// What carries these words, to choose from: `rif` is the way back to each one.
pub fn search(web: &dyn Fetch, q: &str, key: &str) -> Result<Vec<Value>, String> {
    Ok(ask(web, q, 12, key)?.iter().filter_map(|x| {
        let (b, id) = (book(x)?, x["id"].as_str().filter(|i| known(i))?);
        Some(json!({ "isbn": null, "rif": format!("europeana:{id}"), "titolo": b["titolo"], "autore": b.get("autori").map(|a| a[0]["nome"].clone()), "editore": b.get("editori").map(|e| e[0].clone()), "anno": b.get("anno_pubblicazione"), "fonte": "Europeana" }))
    }).collect())
}

/// "/9200365/BibliographicResource_1000054835908"
fn known(id: &str) -> bool { re!(r"\A/[0-9A-Za-z_]{1,20}/[0-9A-Za-z_-]{1,200}\z").is_match(id) }

pub fn one(web: &dyn Fetch, id: &str, key: &str) -> Result<Option<Book>, String> {
    if !known(id) { return Ok(None); }
    Ok(ask(web, &format!("europeana_id:\"{id}\""), 1, key)?.first().and_then(book))
}

pub fn state(web: &dyn Fetch, key: &str) -> &'static str {
    match ask(web, "libro", 1, key) { Ok(_) => "ok", Err(e) if e == "europeana" => "rifiutato", _ => "muto" }
}
