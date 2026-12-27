//! Who an author is, asked of Wikidata, Wikipedia and Commons only when somebody wants to know: nothing but the name leaves this computer.
use crate::items::{entities, first, down, ids, label, wikidata, word, Got};
use crate::scrape::{get_json, Fetch};
use crate::{text, Error, Res};
use serde_json::{json, Value};

fn s(v: &Value) -> &str { v.as_str().unwrap_or("") }
fn enc(t: &str) -> String { url::form_urlencoded::byte_serialize(t.as_bytes()).collect::<String>().replace('+', "%20") }

/// The people with this name, each with the few words Wikidata tells them apart by.
pub fn search(web: &dyn Fetch, name: &str, l: &str) -> Res<Vec<Value>> {
    let q = format!("{} haswbstatement:P31=Q5", text::collapse(name).chars().take(120).collect::<String>());
    let d = wikidata(web, &format!("query&list=search&srlimit=8&srsearch={}", enc(&q))).map_err(down)?;
    let found: Vec<String> = d["query"]["search"].as_array().into_iter().flatten().filter_map(|x| x["title"].as_str()).filter(|q| is_id(q)).map(String::from).collect();
    let all = entities(web, &found, "labels%7Cdescriptions", l).map_err(down)?;
    Ok(found.iter().filter_map(|q| {
        let e = &all[q];
        let said = [l, "mul", "en", "it"].iter().map(|l| s(&e["descriptions"][*l]["value"])).find(|x| !x.is_empty()).unwrap_or("");
        Some(label(e, l)).filter(|n| !n.is_empty()).map(|n| json!({ "id": q, "nome": n, "descrizione": said }))
    }).collect())
}

pub fn is_id(q: &str) -> bool { re!(r"\AQ\d{1,12}\z").is_match(q) }

/// A date as precise as it is known; none for whoever was born before the year 1.
fn date(e: &Value, p: &str) -> Option<String> {
    let v = &first(e, p)?["value"];
    let t = s(&v["time"]).strip_prefix('+')?.get(..10)?;
    let n = match v["precision"].as_i64()? { 11.. => 10, 10 => 7, 9 => 4, _ => return None };
    Some(t[..n].to_string())
}

/// The beginning of the page on Wikipedia: in the language asked for, else in one of the others the programme speaks.
pub(crate) fn story(web: &dyn Fetch, e: &Value, l: &str) -> Got<Option<(String, String)>> {
    let mut seen = vec![];
    for l in [l, "en", "it", "fr", "de", "es", "ca", "da", "ar", "zh"] {
        let page = s(&e["sitelinks"][format!("{l}wiki")]["title"]);
        if page.is_empty() || seen.contains(&l) { continue }
        seen.push(l);
        let d = get_json(web, &format!("https://{l}.wikipedia.org/w/api.php?action=query&format=json&prop=extracts&exintro=1&explaintext=1&redirects=1&titles={}", enc(page)), None)?.unwrap_or_default();
        let t = d["query"]["pages"].as_object().and_then(|p| p.values().next()).map(|p| text::trim(s(&p["extract"])).to_string()).unwrap_or_default();
        if !t.is_empty() { return Ok(Some((t.chars().take(8000).collect(), format!("https://{l}.wikipedia.org/wiki/{}", enc(&page.replace(' ', "_")))))); }
    }
    Ok(None)
}

/// The portrait, only when its licence is known: it has to be shown beside it.
fn portrait(web: &dyn Fetch, e: &Value) -> Got<Option<Value>> {
    let Some(file) = word(e, "P18") else { return Ok(None) };
    let d = get_json(web, &format!("https://commons.wikimedia.org/w/api.php?action=query&format=json&prop=imageinfo&iiprop=url%7Cextmetadata&iiurlwidth=600&iiextmetadatafilter=LicenseShortName%7CArtist&titles={}", enc(&format!("File:{file}"))), None)?.unwrap_or_default();
    let i = d["query"]["pages"].as_object().and_then(|p| p.values().next()).map(|p| p["imageinfo"][0].clone()).unwrap_or_default();
    let said = |k: &str| text::collapse(&text::strip_tags(s(&i["extmetadata"][k]["value"]))).chars().take(200).collect::<String>();
    // what follows the question mark is only their statistics
    let url = s(&i["thumburl"]).split('?').next().unwrap_or("").to_string();
    let licence = said("LicenseShortName");
    if url.is_empty() || licence.is_empty() { return Ok(None) }
    Ok(Some(json!({ "ritratto_url": url, "ritratto_fonte": s(&i["descriptionurl"]), "ritratto_licenza": licence, "ritratto_autore": said("Artist") })))
}

/// All that is known of one of them, in the fields of an author. What Wikipedia or Commons do not answer is only missing.
pub fn one(web: &dyn Fetch, q: &str, l: &str) -> Res<Value> {
    let gone = || Error::new(404, "Elemento non trovato.");
    if !is_id(q) { return Err(gone()); }
    let all = entities(web, &[q.to_string()], "labels%7Cclaims%7Csitelinks", l).map_err(down)?;
    let e = &all[q];
    if !e["claims"].is_object() { return Err(gone()); }
    let mut v = json!({ "wikidata": q, "data_nascita": date(e, "P569"), "data_morte": date(e, "P570"), "sito_web": word(e, "P856").filter(|u| u.starts_with("http")) });
    let land: Vec<String> = ids(e, "P27").into_iter().take(1).collect();
    if let Ok(n) = entities(web, &land, "labels", l) { if let Some(q) = land.first() { v["nazionalita"] = json!(Some(label(&n[q], l)).filter(|x| !x.is_empty())); } }
    if let Ok(Some((t, from))) = story(web, e, l) { v["biografia"] = json!(t); v["biografia_fonte"] = json!(from); v["biografia_licenza"] = json!("CC BY-SA 4.0"); }
    if let Ok(Some(p)) = portrait(web, e) { v.as_object_mut().unwrap().extend(p.as_object().unwrap().clone()); }
    Ok(v)
}
