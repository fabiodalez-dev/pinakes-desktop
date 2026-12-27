//! Films and series from TMDB, for who has a key of its own.
//! TMDB asks to be named wherever its data are shown, and that a copy is not kept for more than six months
//! as if it were its catalogue: here each item is filled once, when somebody asks for it, and is then theirs.
use crate::{lang, scrape::{get_json, enc, person, put, Fetch}, services};
use serde_json::{json, Map, Value};

type Book = Map<String, Value>;
const API: &str = "https://api.themoviedb.org/3";
/// So many results are shown, each with its director.
const SHOWN: usize = 8;

fn s(v: &Value) -> &str { crate::text::trim(v.as_str().unwrap_or("")) }
fn list(v: &Value) -> impl Iterator<Item = &Value> { v.as_array().into_iter().flatten() }

/// TMDB gives two keys: the long token goes in a header, the short one can only go in the address.
fn ask(web: &dyn Fetch, path: &str, key: &str) -> Result<Option<Value>, String> {
    let bearer = format!("Bearer {key}");
    let k = if key.len() == 32 && key.chars().all(|c| c.is_ascii_hexdigit()) { ("?api_key", key) } else { ("Authorization", bearer.as_str()) };
    get_json(web, &format!("{API}{path}"), Some(k)).map_err(|e| if e == "HTTP 401" { "tmdb".into() } else { e })
}
/// Language and country of the answers, from the language of the interface.
fn tongue(l: &str) -> (&'static str, &'static str) {
    match l { "en" => ("en-US", "US"), "fr" => ("fr-FR", "FR"), "de" => ("de-DE", "DE"), "da" => ("da-DK", "DK"), "es" => ("es-ES", "ES"), "ca" => ("ca-ES", "ES"), "ar" => ("ar-SA", "SA"), "zh" => ("zh-CN", "CN"), _ => ("it-IT", "IT") }
}

pub fn state(web: &dyn Fetch, key: &str) -> &'static str {
    match ask(web, "/configuration", key) { Ok(Some(_)) => "ok", Err(e) if e == "tmdb" => "rifiutato", _ => "muto" }
}

fn makers(d: &Value) -> Vec<String> {
    let crew = list(&d["credits"]["crew"]).filter(|p| p["job"] == "Director");
    crew.chain(list(&d["created_by"])).map(|p| s(&p["name"]).to_string()).filter(|n| !n.is_empty()).take(5).collect()
}

pub fn search(web: &dyn Fetch, q: &str, l: &str, key: &str) -> Result<Vec<Value>, String> {
    let d = ask(web, &format!("/search/multi?include_adult=false&language={}&query={}", tongue(l).0, enc(q)), key)?.unwrap_or_default();
    let found: Vec<&Value> = list(&d["results"]).filter(|x| ["movie", "tv"].contains(&s(&x["media_type"]))).take(SHOWN).collect();
    // two films with the same title are told apart by who made them, which the search does not say
    let by: Vec<Vec<String>> = std::thread::scope(|t| {
        let h: Vec<_> = found.iter().map(|x| t.spawn(move || ask(web, &format!("/{}/{}?append_to_response=credits", s(&x["media_type"]), x["id"]), key).ok().flatten().map(|d| makers(&d)).unwrap_or_default())).collect();
        h.into_iter().map(|t| t.join().unwrap_or_default()).collect()
    });
    Ok(found.iter().zip(by).filter_map(|(x, by)| {
        let title = [&x["title"], &x["name"]].into_iter().map(s).find(|t| !t.is_empty())?;
        let when = [&x["release_date"], &x["first_air_date"]].into_iter().map(s).find(|t| t.len() >= 4).and_then(|t| t.get(..4)?.parse::<i64>().ok());
        Some(json!({ "rif": format!("tmdb:{}/{}", s(&x["media_type"]), x["id"]), "titolo": title, "autore": by.first(), "anno": when, "fonte": "TMDB" }))
    }).collect())
}

/// `which` is "movie/439" or "tv/1396".
pub fn one(web: &dyn Fetch, which: &str, l: &str, key: &str) -> Result<Option<Book>, String> {
    let ((say, land), film) = (tongue(l), which.starts_with("movie/"));
    let more = if film { "credits,release_dates,external_ids" } else { "credits,content_ratings,external_ids" };
    let Some(d) = ask(web, &format!("/{which}?language={say}&append_to_response={more}"), key)? else { return Ok(None) };
    let mut b = Book::new();
    put(&mut b, "titolo", s(if film { &d["title"] } else { &d["name"] }));
    if !b.contains_key("titolo") { return Ok(None); }
    crate::metadata::tmdb(&mut b,&d,film);
    for n in makers(&d) { person(&mut b, &n, "principale"); }
    put(&mut b, "interpreti", list(&d["credits"]["cast"]).map(|p| s(&p["name"])).filter(|n| !n.is_empty()).take(12).collect::<Vec<_>>().join(", "));
    let house = list(&d["networks"]).chain(list(&d["production_companies"])).map(|c| s(&c["name"])).find(|n| !n.is_empty());
    if let Some(n) = house { b.insert("editori".into(), json!([n])); }
    put(&mut b, "parole_chiave", list(&d["genres"]).map(|g| s(&g["name"])).filter(|n| !n.is_empty()).collect::<Vec<_>>().join(", "));
    put(&mut b, "original_languages", lang::normalize(s(&d["original_language"])));
    if let Some(y) = s(if film { &d["release_date"] } else { &d["first_air_date"] }).get(..4).and_then(|y| y.parse::<i64>().ok()) { put(&mut b, "anno_pubblicazione", y); }
    if let Some(m) = d["runtime"].as_i64().filter(|m| *m > 0) { put(&mut b, "durata_minuti", m); }
    put(&mut b, "collana", s(&d["belongs_to_collection"]["name"]));
    // the age of the country of the reader; that of another one would mean something else
    let ages = list(&d["release_dates"]["results"]).filter(|r| r["iso_3166_1"] == land).flat_map(|r| list(&r["release_dates"])).map(|r| s(&r["certification"]));
    let ages = ages.chain(list(&d["content_ratings"]["results"]).filter(|r| r["iso_3166_1"] == land).map(|r| s(&r["rating"])));
    put(&mut b, "classificazione_eta", ages.filter(|a| !a.is_empty()).take(1).map(|a| if land == "IT" && a == "T" { "T (per tutti)" } else { a }).collect::<String>());
    let mut plot = s(&d["overview"]).to_string();
    if plot.is_empty() && say != "en-US" {
        plot = ask(web, &format!("/{which}?language=en-US"), key).ok().flatten().map(|d| s(&d["overview"]).to_string()).unwrap_or_default();
    }
    if !plot.is_empty() { put(&mut b, "descrizione", format!("{plot} (TMDB)")); }
    if let Some(p) = d["poster_path"].as_str().filter(|p| p.starts_with('/')) { put(&mut b, "copertina_url", format!("https://image.tmdb.org/t/p/w780{p}")); }
    b.insert("tipo_media".into(), json!("dvd"));
    let mut n = json!({ "tmdb": which });
    for (k, v) in [("imdb", s(&d["external_ids"]["imdb_id"])), ("wikidata", s(&d["external_ids"]["wikidata_id"]))] {
        if let Some(v) = services::number(k, v) { n[k] = json!(v); }
    }
    b.insert("identificatori".into(), n);
    Ok(Some(b))
}
