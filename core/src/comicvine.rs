//! Comics from Comic Vine, for who has a key of its own. It asks to be named beside its data, and an application
//! that says who it is; the key can only go in the address, so it is added as the request leaves and is never written down.
use crate::{scrape::{enc, get_json, person, put, Fetch}, services, text};
use serde_json::{json, Map, Value};

type Book = Map<String, Value>;
const API: &str = "https://comicvine.gamespot.com/api";
const SHOWN: usize = 15;
/// What an issue is asked for: the whole of it would be a hundred times larger.
const ISSUE: &str = "id,name,issue_number,cover_date,store_date,description,image,volume,person_credits,character_credits,story_arc_credits,team_credits,location_credits";

fn s(v: &Value) -> &str { text::trim(v.as_str().unwrap_or("")) }
fn list(v: &Value) -> impl Iterator<Item = &Value> { v.as_array().into_iter().flatten() }
fn year(v: &Value) -> Option<i64> { [&v["cover_date"], &v["store_date"]].into_iter().find_map(|d| s(d).get(..4)?.parse().ok()) }

/// An error of its own comes inside an answer that looks good: 100 is the key, 101 is "not there", 107 is "too many questions".
fn ask(web: &dyn Fetch, path: &str, key: &str) -> Result<Option<Value>, String> {
    let v = match get_json(web, &format!("{API}{path}"), Some(("?api_key", key))) {
        Ok(Some(v)) => v,
        Ok(None) => return Ok(None),
        Err(e) if e == "HTTP 401" => return Err("comicvine".into()),
        Err(e) if e == "HTTP 420" => return Err("HTTP 429".into()),
        Err(e) => return Err(e),
    };
    match v["status_code"].as_i64() { Some(1) => Ok(Some(v)), Some(100) => Err("comicvine".into()), Some(101) => Ok(None), Some(107) => Err("HTTP 429".into()), _ => Err("HTTP 502".into()) }
}
pub fn state(web: &dyn Fetch, key: &str) -> &'static str {
    match ask(web, "/publishers/?format=json&limit=1&field_list=id", key) { Ok(Some(_)) => "ok", Err(e) if e == "comicvine" => "rifiutato", _ => "muto" }
}

/// "Saga #12", and the name of the issue when it has one.
fn title(x: &Value) -> String {
    let (series, n, own) = (s(&x["volume"]["name"]), s(&x["issue_number"]), s(&x["name"]));
    let of = if n.is_empty() { series.to_string() } else { format!("{series} #{n}") };
    if series.is_empty() { own.into() } else if own.is_empty() { of } else { format!("{of}: {own}") }
}

pub fn search(web: &dyn Fetch, q: &str, key: &str) -> Result<Vec<Value>, String> {
    let d = ask(web, &format!("/search/?format=json&resources=issue&limit={SHOWN}&field_list=id,name,issue_number,cover_date,store_date,volume&query={}", enc(q)), key)?.unwrap_or_default();
    Ok(list(&d["results"]).filter(|x| x["id"].is_i64() && !title(x).is_empty()).take(SHOWN).map(|x| json!({ "rif": format!("comicvine:4000-{}", x["id"]), "titolo": title(x), "anno": year(x), "fonte": "Comic Vine" })).collect())
}

/// `which` is "4000-123456", the number of an issue.
pub fn one(web: &dyn Fetch, which: &str, key: &str) -> Result<Option<Book>, String> {
    let Some(d) = ask(web, &format!("/issue/{which}/?format=json&field_list={ISSUE}"), key)? else { return Ok(None) };
    let x = &d["results"];
    let mut b = Book::new();
    put(&mut b, "titolo", title(x));
    if !b.contains_key("titolo") { return Ok(None); }
    b.insert("tipo_media".into(), json!("fumetto"));
    put(&mut b, "collana", s(&x["volume"]["name"]));
    put(&mut b, "numero_serie", s(&x["issue_number"]));
    if let Some(y) = year(x) { b.insert("anno_pubblicazione".into(), json!(y)); }
    // one person may have done more than one thing: "writer, penciler"
    for (word, role) in [("writer", "sceneggiatore"), ("pencil", "disegnatore"), ("artist", "disegnatore"), ("inker", "inchiostratore"), ("color", "colorista"), ("letter", "letterista"), ("editor", "curatore")] {
        for p in list(&x["person_credits"]).filter(|p| s(&p["role"]).to_lowercase().split(',').any(|r| r.trim().starts_with(word))) { person(&mut b, s(&p["name"]), role); }
    }
    let names = |k: &str, n: usize| list(&x[k]).map(|c| s(&c["name"])).filter(|n| !n.is_empty()).take(n).collect::<Vec<_>>().join(", ");
    put(&mut b, "personaggi", names("character_credits", 40));
    crate::metadata::scalar(&mut b,"data_copertina",&x["cover_date"]);
    crate::metadata::scalar(&mut b,"data_pubblicazione",&x["store_date"]);
    crate::metadata::add(&mut b,"squadre",&names("team_credits",12));
    crate::metadata::add(&mut b,"luoghi",&names("location_credits",12));
    let covers=list(&x["person_credits"]).filter(|p|s(&p["role"]).to_lowercase().contains("cover")).map(|p|s(&p["name"])).collect::<Vec<_>>().join(", ");
    crate::metadata::add(&mut b,"copertinista",&covers);
    put(&mut b, "arco", names("story_arc_credits", 5));
    let plot = text::html_to_plain(s(&x["description"]));
    if !plot.is_empty() { put(&mut b, "descrizione", format!("{plot} (Comic Vine)")); }
    put(&mut b, "copertina_url", s(&x["image"]["super_url"]));
    // who publishes it and how many issues there are is told by the series; without them the issue is still there
    if let Some(v) = x["volume"]["id"].as_i64().and_then(|i| ask(web, &format!("/volume/4050-{i}/?format=json&field_list=id,name,count_of_issues,publisher"), key).ok().flatten()) {
        let v = &v["results"];
        if !s(&v["publisher"]["name"]).is_empty() { b.insert("editori".into(), json!([s(&v["publisher"]["name"])])); }
        if let Some(n) = v["count_of_issues"].as_i64().filter(|n| *n > 0) { b.insert("collana_volumi".into(), json!(n)); }
    }
    if let Some(n) = services::number("comicvine", which) { b.insert("identificatori".into(), json!({ "comicvine": n })); }
    Ok(Some(b))
}
