//! Records and films. Discogs (with the owner's token) and MusicBrainz know records, Deezer lends
//! a cover, Wikidata and Wikipedia know films.
use crate::{comicvine, isbn, lang, scrape::{self, enc, get_json, person, put, Fetch, Keys}, services, text, tmdb, Error, Res};
use serde_json::{json, Map, Value};

type Book = Map<String, Value>;
pub(crate) type Got<T> = Result<T, String>;

fn s(v: &Value) -> &str {
    text::trim(v.as_str().unwrap_or(""))
}
fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
fn year(s: &str) -> Option<i64> {
    re!(r"\b(1[89]\d\d|20\d\d)\b").captures(s).and_then(|m| m[1].parse().ok())
}
fn clock(seconds: i64) -> String {
    if seconds >= 3600 { format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60) } else { format!("{}:{:02}", seconds / 60, seconds % 60) }
}
/// "9:22" or "1:02:03" in seconds.
fn seconds(s: &str) -> i64 {
    s.split(':').try_fold(0, |t, x| x.trim().parse::<i64>().ok().map(|x| t * 60 + x)).unwrap_or(0)
}
fn credited(b: &mut Book, names: impl Iterator<Item = String>) {
    for n in names {
        person(b, &n, "principale");
    }
}

/// Keeps the numbers the item has on other sites, when they look like one.
fn numbered(b: &mut Book, all: &[(&str, String)]) {
    let good: Map<String, Value> = all.iter().filter(|(_, v)| v != "0").filter_map(|(k, v)| Some((k.to_string(), json!(services::number(k, v)?)))).collect();
    if !good.is_empty() { b.insert("identificatori".into(), Value::Object(good)); }
}

// ---- Discogs ---------------------------------------------------------------

pub(crate) fn discogs(web: &dyn Fetch, path: &str, token: &str) -> Got<Option<Value>> {
    get_json(web, &format!("https://api.discogs.com{path}"), Some(("Authorization", &format!("Discogs token={token}")))).map_err(|e| if e == "HTTP 401" { "token".into() } else { e })
}
/// Discogs numbers people who share a name: "Prince (2)".
fn plain(n: &str) -> String {
    text::collapse(&re!(r"\s*\(\d+\)$").replace(text::trim(n), "")).trim_end_matches('*').into()
}

pub fn from_discogs(r: &Value) -> Option<Book> {
    let mut b = Book::new();
    put(&mut b, "titolo", s(&r["title"]));
    credited(&mut b, list(&r["artists"]).map(|a| plain(s(&a["name"]))).filter(|n| !n.eq_ignore_ascii_case("various")));
    if let Some(y) = r["year"].as_i64().filter(|y| *y > 0) { b.insert("anno_pubblicazione".into(), json!(y)); }
    crate::metadata::discogs(&mut b,r);
    let l = &r["labels"][0];
    if !s(&l["name"]).is_empty() { b.insert("editori".into(), json!([plain(s(&l["name"]))])); }
    if !s(&l["catno"]).eq_ignore_ascii_case("none") { put(&mut b, "numero_catalogo", s(&l["catno"])); }
    put(&mut b, "paese", s(&r["country"]));
    put(&mut b, "collana", plain(s(&r["series"][0]["name"])));
    let f = &r["formats"][0];
    let kind = s(&f["name"]);
    let qty = s(&f["qty"]).parse::<i64>().unwrap_or(1);
    let detail: Vec<&str> = list(&f["descriptions"]).map(s).filter(|d| !d.is_empty()).collect();
    put(&mut b, "formato", format!("{}{kind}{}{}", if qty > 1 { format!("{qty} × ") } else { String::new() }, if detail.is_empty() { "" } else { ", " }, detail.join(", ")));
    let video = ["dvd", "blu-ray", "vhs", "laserdisc"].iter().any(|v| kind.to_lowercase().contains(v));
    b.insert("tipo_media".into(), json!(if video { "dvd" } else { "disco" }));
    let mut words: Vec<&str> = vec![];
    for w in list(&r["genres"]).chain(list(&r["styles"])).map(s) {
        if !w.is_empty() && !words.contains(&w) { words.push(w) }
    }
    put(&mut b, "parole_chiave", words.join(", "));
    let (mut tracks, mut total) = (vec![], 0);
    for t in list(&r["tracklist"]).flat_map(|t| std::iter::once(t).chain(list(&t["sub_tracks"]))) {
        let (title, long) = (s(&t["title"]), s(&t["duration"]));
        if title.is_empty() { continue }
        if t["type_"] == "heading" { tracks.push(title.to_string()); continue }
        total += seconds(long);
        let at = s(&t["position"]);
        tracks.push(format!("{}{title}{}", if at.is_empty() { String::new() } else { format!("{at}. ") }, if long.is_empty() { String::new() } else { format!(" ({long})") }));
    }
    if !tracks.is_empty() { b.insert("tracce".into(), json!(tracks.join("\n"))); }
    if total > 0 { b.insert("durata_minuti".into(), json!((total + 30) / 60)); }
    let crew: Vec<String> = list(&r["extraartists"]).filter(|p| !s(&p["name"]).is_empty() && !s(&p["role"]).is_empty()).take(40).map(|p| format!("{} ({})", plain(s(&p["name"])), s(&p["role"]))).collect();
    put(&mut b, "interpreti", crew.join(", "));
    put(&mut b, "descrizione", s(&r["notes"]));
    if let Some(e) = list(&r["identifiers"]).filter(|i| i["type"] == "Barcode").find_map(|i| isbn::normalize_ean(s(&i["value"]))) { b.insert("ean".into(), json!(e)); }
    let img = list(&r["images"]).find(|i| i["type"] == "primary").or(r["images"].get(0));
    put(&mut b, "copertina_url", img.map(|i| s(&i["uri"])).unwrap_or(""));
    numbered(&mut b, &[("discogs_release", r["id"].to_string()), ("discogs_master", r["master_id"].to_string())]);
    b.contains_key("titolo").then_some(b)
}

// ---- MusicBrainz -----------------------------------------------------------

const MB: &str = "https://musicbrainz.org/ws/2/release";

fn mb_artists(r: &Value) -> impl Iterator<Item = String> + '_ {
    list(&r["artist-credit"]).map(|a| s(&a["name"]).to_string()).filter(|n| n != "Various Artists")
}
fn mb_format(r: &Value) -> String {
    let mut f: Vec<(String, usize)> = vec![];
    for m in list(&r["media"]).map(|m| s(&m["format"])).filter(|m| !m.is_empty()) {
        match f.iter_mut().find(|x| x.0 == m) { Some(x) => x.1 += 1, None => f.push((m.into(), 1)) }
    }
    f.iter().map(|(n, q)| if *q > 1 { format!("{q} × {n}") } else { n.clone() }).collect::<Vec<_>>().join(" + ")
}

pub fn from_musicbrainz(r: &Value) -> Option<Book> {
    let mut b = Book::new();
    put(&mut b, "titolo", s(&r["title"]));
    put(&mut b, "edizione", s(&r["disambiguation"]));
    credited(&mut b, mb_artists(r));
    if let Some(y) = year(s(&r["date"])).or(year(s(&r["release-group"]["first-release-date"]))) { b.insert("anno_pubblicazione".into(), json!(y)); }
    crate::metadata::scalar(&mut b,"data_pubblicazione",&r["date"]);
    crate::metadata::scalar(&mut b,"prima_uscita",&r["release-group"]["first-release-date"]);
    crate::metadata::scalar(&mut b,"tipo_uscita",&r["release-group"]["primary-type"]);
    crate::metadata::scalar(&mut b,"confezione",&r["packaging"]);
    if let Some(media)=r["media"].as_array().filter(|l| !l.is_empty()) {crate::metadata::add(&mut b,"supporti",&media.len().to_string());}
    let l = &r["label-info"][0];
    if !s(&l["label"]["name"]).is_empty() { b.insert("editori".into(), json!([s(&l["label"]["name"])])); }
    put(&mut b, "numero_catalogo", s(&l["catalog-number"]));
    put(&mut b, "paese", s(&r["release-events"][0]["area"]["name"]));
    let f = mb_format(r);
    let video = ["dvd-video", "blu-ray", "vhs"].iter().any(|v| f.to_lowercase().contains(v));
    b.insert("tipo_media".into(), json!(if video { "dvd" } else { "disco" }));
    put(&mut b, "formato", f);
    let mut genres: Vec<&Value> = list(&r["genres"]).chain(list(&r["release-group"]["genres"])).collect();
    genres.sort_by_key(|g| -g["count"].as_i64().unwrap_or(0));
    let mut words: Vec<&str> = vec![];
    for w in genres.into_iter().map(|g| s(&g["name"])) { if !words.contains(&w) { words.push(w) } }
    put(&mut b, "parole_chiave", words.into_iter().take(8).collect::<Vec<_>>().join(", "));
    if let Some(v)=b.get("parole_chiave").cloned(){crate::metadata::scalar(&mut b,"generi",&v);}
    let many = list(&r["media"]).count() > 1;
    let (mut tracks, mut total) = (vec![], 0);
    for m in list(&r["media"]) {
        for t in list(&m["tracks"]) {
            let long = t["length"].as_i64().unwrap_or(0) / 1000;
            total += long;
            tracks.push(format!("{}{}. {}{}", if many { format!("{}-", m["position"]) } else { String::new() }, s(&t["number"]), s(&t["title"]), if long > 0 { format!(" ({})", clock(long)) } else { String::new() }));
        }
    }
    if !tracks.is_empty() { b.insert("tracce".into(), json!(tracks.join("\n"))); }
    if total > 0 { b.insert("durata_minuti".into(), json!((total + 30) / 60)); }
    if let Some(e) = isbn::normalize_ean(s(&r["barcode"])) { b.insert("ean".into(), json!(e)); }
    if r["cover-art-archive"]["front"] == true { put(&mut b, "copertina_url", format!("https://coverartarchive.org/release/{}/front-500", s(&r["id"]))); }
    numbered(&mut b, &[("mb_release", s(&r["id"]).into()), ("mb_gruppo", s(&r["release-group"]["id"]).into())]);
    b.contains_key("titolo").then_some(b)
}

const DZ: &str = "https://api.deezer.com";

/// What Deezer knows of a record. Its date is that of the digital edition, so the year is left out.
fn from_deezer(r: &Value) -> Option<Book> {
    let mut b = Book::new();
    put(&mut b, "titolo", s(&r["title"]));
    let main: Vec<String> = list(&r["contributors"]).filter(|c| c["role"] == "Main").map(|c| s(&c["name"]).to_string()).collect();
    let who = if main.is_empty() { vec![s(&r["artist"]["name"]).to_string()] } else { main };
    credited(&mut b, who.into_iter().filter(|n| !n.is_empty() && n != "Various Artists"));
    if !s(&r["label"]).is_empty() { b.insert("editori".into(), json!([s(&r["label"])])); }
    b.insert("tipo_media".into(), json!("disco"));
    put(&mut b, "parole_chiave", list(&r["genres"]["data"]).map(|g| s(&g["name"])).collect::<Vec<_>>().join(", "));
    crate::metadata::add(&mut b,"generi",&crate::metadata::joined(&r["genres"]["data"],"name"));
    crate::metadata::scalar(&mut b,"tipo_uscita",&r["record_type"]);
    let time = |t: &Value| t["duration"].as_i64().unwrap_or(0);
    let tracks: Vec<String> = list(&r["tracks"]["data"]).enumerate().map(|(i, t)| format!("{}. {} ({})", i + 1, s(&t["title"]), clock(time(t)))).collect();
    if !tracks.is_empty() { b.insert("tracce".into(), json!(tracks.join("\n"))); }
    let total: i64 = list(&r["tracks"]["data"]).map(time).sum();
    if total > 0 { b.insert("durata_minuti".into(), json!((total + 30) / 60)); }
    put(&mut b, "copertina_url", s(&r["cover_xl"]));
    b.contains_key("titolo").then_some(b)
}

/// A large cover when the catalogue that knew the record had none.
fn deezer(web: &dyn Fetch, b: &Book) -> Option<String> {
    let (title, who) = (s(b.get("titolo")?), b.get("autori").map(|a| s(&a[0]["nome"]).to_string()).unwrap_or_default());
    let cover = |x: &Value| Some(s(&x["cover_xl"]).to_string()).filter(|u| !u.is_empty());
    let by_code = b.get("ean").and_then(|e| get_json(web, &format!("{DZ}/album/upc:{}", s(e)), None).ok().flatten());
    if let Some(u) = by_code.as_ref().and_then(cover) { return Some(u); }
    let d = get_json(web, &format!("{DZ}/search/album?q={}&limit=10", enc(&format!("{who} {title}"))), None).ok()??;
    // "London Calling (Remastered)" has the cover of "London Calling"
    let bare = |t: &str| text::fold(t.split(" (").next().unwrap_or(t));
    let same = |a: &str, b: &str| bare(a) == bare(b);
    let hit = list(&d["data"]).find(|x| same(s(&x["title"]), title) && (who.is_empty() || same(s(&x["artist"]["name"]), &who)))?;
    cover(hit)
}

// ---- Wikidata --------------------------------------------------------------

const WD: &str = "https://www.wikidata.org/w/api.php?format=json&action=";

pub(crate) fn ids(e: &Value, p: &str) -> Vec<String> {
    let c: Vec<&Value> = list(&e["claims"][p]).filter(|c| c["rank"] != "deprecated").collect();
    c.iter().filter_map(|c| c["mainsnak"]["datavalue"]["value"]["id"].as_str()).map(String::from).collect()
}
/// The first good value of a property that is a word: the preferred one, else one not deprecated.
pub(crate) fn word(e: &Value, p: &str) -> Option<String> {
    let of = |rank: &str| list(&e["claims"][p]).filter(|c| c["rank"] == rank).find_map(|c| c["mainsnak"]["datavalue"]["value"].as_str().map(String::from));
    of("preferred").or_else(|| of("normal"))
}
/// The value of a property that is not a word, chosen the same way.
pub(crate) fn first<'a>(e: &'a Value, p: &str) -> Option<&'a Value> {
    let of = |rank: &str| list(&e["claims"][p]).find(|c| c["rank"] == rank && c["mainsnak"]["datavalue"].is_object()).map(|c| &c["mainsnak"]["datavalue"]);
    of("preferred").or_else(|| of("normal"))
}
/// The pages of the same film on the other sites.
fn elsewhere(b: &mut Book, q: &str, e: &Value) {
    let w = |p: &str| word(e, p).unwrap_or_default();
    let tmdb = word(e, "P4947").map(|n| format!("movie/{n}")).or_else(|| word(e, "P4983").map(|n| format!("tv/{n}"))).unwrap_or_default();
    numbered(b, &[("wikidata", q.into()), ("imdb", w("P345")), ("tmdb", tmdb), ("rotten", w("P1258")), ("metacritic", w("P1712")), ("letterboxd", w("P6127"))]);
}
fn first_year(e: &Value) -> Option<i64> {
    list(&e["claims"]["P577"]).filter_map(|c| c["mainsnak"]["datavalue"]["value"]["time"].as_str()?.get(1..5)?.parse().ok()).min()
}
pub(crate) fn label(e: &Value, l: &str) -> String {
    [l, "mul", "en", "it"].iter().map(|l| s(&e["labels"][*l]["value"])).find(|x| !x.is_empty()).unwrap_or("").into()
}
/// Whether Discogs takes the token. Its search is only for who has one.
pub fn token_state(web: &dyn Fetch, token: &str) -> &'static str {
    match discogs(web, "/database/search?type=release&per_page=1&q=a", token) {
        Ok(Some(_)) => "ok",
        Err(e) if e == "token" => "rifiutato",
        _ => "muto",
    }
}

/// Wikidata can say "too busy" with a good status: asked again a moment later, and never taken for "nothing found".
pub(crate) fn wikidata(web: &dyn Fetch, what: &str) -> Got<Value> {
    for turn in 0..3 {
        if turn > 0 { std::thread::sleep(std::time::Duration::from_millis(700)); }
        let d = get_json(web, &format!("{WD}{what}"), None)?.unwrap_or_default();
        let code = s(&d["error"]["code"]);
        if code == "ratelimited" { return Err("HTTP 429".into()); }
        if !(code.contains("busy") || code == "maxlag" || code.starts_with("internal_api_error")) { return Ok(d); }
    }
    Err("HTTP 503".into())
}
pub(crate) fn entities(web: &dyn Fetch, q: &[String], props: &str, l: &str) -> Got<Value> {
    if q.is_empty() { return Ok(json!({})); }
    Ok(wikidata(web, &format!("wbgetentities&ids={}&props={props}&languages={l}%7Cen%7Cit%7Cmul", q.join("%7C")))?["entities"].take())
}

/// What Wikidata calls a video game and a game for a table: with the films, what is looked for there.
const VIDEO_GAMES: [&str; 5] = ["Q7889", "Q16070115", "Q4393107", "Q21125433", "Q1121542"];
const TABLE_GAMES: [&str; 5] = ["Q131436", "Q788553", "Q142714", "Q734698", "Q1643932"];

/// A quantity in one of these units; 1 is a plain number.
fn amount(e: &Value, p: &str, units: &[&str]) -> Option<i64> {
    let v = list(&e["claims"][p]).filter(|c| c["rank"] != "deprecated").map(|c| &c["mainsnak"]["datavalue"]["value"]).find(|v| units.iter().any(|u| s(&v["unit"]).rsplit('/').next() == Some(u)))?;
    s(&v["amount"]).trim_start_matches('+').parse::<f64>().ok().map(|m| m.round() as i64).filter(|n| *n > 0)
}

/// Who made a game goes where a film has its director: the studio of a video game, the designers of a board game.
fn game(web: &dyn Fetch, q: &str, e: &Value, l: &str) -> Got<Option<Book>> {
    let table = !ids(e, "P31").iter().any(|k| VIDEO_GAMES.contains(&k.as_str()));
    let get = |p: &str, n: usize| ids(e, p).into_iter().take(n).collect::<Vec<_>>();
    let designers = get("P287", 5);
    let by = if table && !designers.is_empty() { designers } else { get("P178", 3) };
    let (drawn, house, on, land, kind, series, pegi) = (get("P110", 5), get("P123", 2), get("P400", 12), get("P495", 3), get("P136", 5), get("P179", 1), get("P908", 1));
    let need: Vec<String> = [&by, &drawn, &house, &on, &land, &kind, &series, &pegi].into_iter().flatten().cloned().collect();
    // at most 37: they fit in one question
    let names = entities(web, &need, "labels", l)?;
    let say = |v: &[String]| v.iter().map(|i| label(&names[i], l)).filter(|n| !n.is_empty()).collect::<Vec<_>>();
    let mut b = Book::new();
    put(&mut b, "titolo", label(e, l));
    b.insert("tipo_media".into(), json!(if table { "gioco" } else { "videogioco" }));
    credited(&mut b, say(&by).into_iter());
    for n in say(&drawn) { person(&mut b, &n, "illustratore"); }
    if !house.is_empty() { b.insert("editori".into(), json!(say(&house))); }
    put(&mut b, "piattaforma", say(&on).join(", "));
    put(&mut b, "paese", say(&land).join(", "));
    put(&mut b, "parole_chiave", say(&kind).join(", "));
    put(&mut b, "collana", say(&series).join(""));
    let players = match (amount(e, "P1872", &["1"]), amount(e, "P1873", &["1"])) { (Some(a), Some(z)) if a < z => format!("{a}-{z}"), (Some(a), Some(_)) => a.to_string(), (Some(a), None) => format!("{a}+"), (None, Some(1)) => "1".into(), (None, Some(z)) => format!("1-{z}"), _ => String::new() };
    put(&mut b, "giocatori", players);
    // minutes, or hours
    if let Some(m) = amount(e, "P2047", &["Q7727"]).or_else(|| amount(e, "P2047", &["Q25235"]).map(|h| h * 60)) { b.insert("durata_minuti".into(), json!(m)); }
    let pegi = say(&pegi).join("");
    let age = amount(e, "P2899", &["1", "Q24564698", "Q577"]).map(|a| format!("{a}+"));
    put(&mut b, "classificazione_eta", age.unwrap_or(if pegi.is_empty() || pegi.contains("PEGI") { pegi } else { format!("PEGI {pegi}") }));
    if let Some(y) = first_year(e) { b.insert("anno_pubblicazione".into(), json!(y)); }
    crate::metadata::wikidata(web,&mut b,e,l,if table {"gioco"}else{"videogioco"});
    numbered(&mut b, &[("wikidata", q.into()), ("bgg", word(e, "P2339").unwrap_or_default())]);
    told(web, e, l, &mut b);
    Ok(b.contains_key("titolo").then_some(b))
}

fn film(web: &dyn Fetch, q: &str, l: &str) -> Got<Option<Book>> {
    let all = entities(web, &[q.to_string()], "labels%7Cclaims%7Csitelinks", l)?;
    let e = &all[q];
    if !e["claims"].is_object() { return Ok(None); }
    if ids(e, "P31").iter().any(|k| VIDEO_GAMES.iter().chain(&TABLE_GAMES).any(|g| g == k)) { return game(web, q, e, l); }
    let get = |p: &str, n: usize| ids(e, p).into_iter().take(n).collect::<Vec<_>>();
    let (by, cast, studio, land, tongue, kind) = (get("P57", 5), get("P161", 12), get("P272", 1), get("P495", 3), get("P364", 1), get("P136", 5));
    let need: Vec<String> = [&by, &cast, &studio, &land, &tongue, &kind].into_iter().flatten().cloned().collect();
    // the service takes fifty names at a time, and these are at most 27
    let names = entities(web, &need, "labels", l)?;
    let say = |v: &[String]| v.iter().map(|i| label(&names[i], l)).filter(|n| !n.is_empty()).collect::<Vec<_>>();
    let mut b = Book::new();
    put(&mut b, "titolo", label(e, l));
    credited(&mut b, say(&by).into_iter());
    put(&mut b, "interpreti", say(&cast).join(", "));
    if let Some(n) = say(&studio).first() { b.insert("editori".into(), json!([n])); }
    put(&mut b, "paese", say(&land).join(", "));
    put(&mut b, "parole_chiave", say(&kind).join(", "));
    if let Some(t) = tongue.first() { put(&mut b, "original_languages", lang::normalize(&label(&names[t], "en"))); }
    if let Some(y) = first_year(e) { b.insert("anno_pubblicazione".into(), json!(y)); }
    let long = &e["claims"]["P2047"][0]["mainsnak"]["datavalue"]["value"];
    if let Some(m) = s(&long["amount"]).trim_start_matches('+').parse::<f64>().ok().filter(|_| s(&long["unit"]).ends_with("Q7727")) { b.insert("durata_minuti".into(), json!(m.round() as i64)); }
    b.insert("tipo_media".into(), json!("dvd"));
    crate::metadata::wikidata(web,&mut b,e,l,"dvd");
    elsewhere(&mut b, q, e);
    told(web, e, l, &mut b);
    Ok(b.contains_key("titolo").then_some(b))
}
/// The plot comes from Wikipedia, in the reader's language when there is one.
fn told(web: &dyn Fetch, e: &Value, l: &str, b: &mut Book) {
    for l in [l, "en"] {
        let page = s(&e["sitelinks"][format!("{l}wiki")]["title"]);
        if page.is_empty() { continue }
        if let Ok(Some(w)) = get_json(web, &format!("https://{l}.wikipedia.org/api/rest_v1/page/summary/{}", enc(&page.replace(' ', "_")).replace('+', "%20")), None) {
            if !s(&w["extract"]).is_empty() { put(b, "descrizione", format!("{} (Wikipedia, CC BY-SA)", s(&w["extract"]))); }
            put(b, "copertina_url", s(&w["originalimage"]["source"]));
        }
        break;
    }
}

/// A film as TMDB tells it, with what only Wikidata has: the country in the reader's language, the other sites.
fn film_of_tmdb(web: &dyn Fetch, which: &str, l: &str, key: &str) -> Got<Option<Book>> {
    let Some(mut b) = tmdb::one(web, which, l, key)? else { return Ok(None) };
    let q = s(&b["identificatori"]["wikidata"]).to_string();
    // it is an addition: the film is already there without it
    if let Some(w) = (!q.is_empty()).then(|| film(web, &q, l).ok().flatten()).flatten() {
        for (k, v) in w {
            if k == "identificatori" {
                for (k, v) in v.as_object().unwrap() { b["identificatori"].as_object_mut().unwrap().entry(k.clone()).or_insert(v.clone()); }
            } else if k=="extra" {crate::metadata::merge(&mut b,&v);}
            else { b.entry(k).or_insert(v); }
        }
    }
    Ok(Some(b))
}

// ---- one door --------------------------------------------------------------

fn answer(web: &dyn Fetch, b: Option<Book>, from: &str) -> Res<Value> {
    let mut b = b.ok_or_else(none)?;
    let mut used = vec![from];
    if b.get("tipo_media").is_some_and(|t| t == "disco") && !b.contains_key("copertina_url") {
        if let Some(u) = deezer(web, &b) {
            b.insert("copertina_url".into(), json!(u));
            used.push("Deezer");
        }
    }
    let covers: Vec<Value> = b.get("copertina_url").cloned().into_iter().collect();
    Ok(json!({ "libro": b, "fonti": used, "copertine": covers, "errori": [] }))
}
fn none() -> Error {
    Error::new(404, "Nessun catalogo conosce questo codice. Prova a cercare il titolo, o inserisci i dati a mano.")
}
pub(crate) fn down(e: String) -> Error {
    // the connection works: the catalogue only wants fewer questions
    if e.ends_with(" 429") { return Error::new(429, "Troppe ricerche ravvicinate per questo catalogo: riprova tra un minuto.").with(json!({ "attesa": 60 })); }
    if e == "bgg" { return Error::new(502,"BoardGameGeek rifiuta il token. Controllalo nelle impostazioni."); }
    if e == "europeana" { return Error::new(502, "Europeana rifiuta la chiave: controllala nelle impostazioni."); }
    if e == "tmdb" { return Error::new(502, "TMDB rifiuta la chiave: controllala nelle impostazioni."); }
    if e == "comicvine" { return Error::new(502, "Comic Vine rifiuta la chiave: controllala nelle impostazioni."); }
    if e == "token" { Error::new(502, "Discogs rifiuta il token: controllalo nelle impostazioni.") } else { Error::new(502, "I cataloghi non rispondono: controlla la connessione e riprova.").with(json!(e)) }
}

/// By the barcode on the back, or by the catalogue number of the label. A server of one's own is asked
/// for the barcodes too, as the plugin of Pinakes on the web does; the catalogues fill what it leaves out.
pub fn by_code(web: &dyn Fetch, code: &str, keys: &Keys) -> Res<Value> {
    let ean = isbn::normalize_ean(code);
    let digits: String = code.chars().filter(char::is_ascii_digit).collect();
    let mine = match (&ean, &keys.custom_url) { (Some(_), Some(_)) => scrape::custom(web, keys, &digits), _ => Ok(None) };
    let (mut mine, wrong) = match mine { Ok(b) => (b, None), Err(e) => (None, Some(json!([{ "nome": scrape::CUSTOM, "errore": e }]))) };
    let known = catalogues_by_code(web, code, keys);
    let Some(mut b) = mine.take() else {
        return known.map(|mut v| { if let Some(w) = wrong { v["errori"] = w; } v });
    };
    let mut v = match known {
        Ok(v) => v,
        Err(_) => json!({ "libro": {}, "fonti": [], "copertine": [], "errori": [] }),
    };
    let own = b.remove("copertina_url");
    for (k, x) in v["libro"].as_object().into_iter().flatten() {
        if k == "extra" {crate::metadata::merge(&mut b,x);}
        else if k != "copertina_url" { b.entry(k.clone()).or_insert(x.clone()); }
    }
    let covers = v["copertine"].as_array_mut().unwrap();
    let late = scrape::own_cover_first(web, covers, own);
    covers.extend(late);
    if let Some(c) = covers.first() { b.insert("copertina_url".into(), c.clone()); }
    b.insert("ean".into(), json!(ean));
    v["fonti"].as_array_mut().unwrap().insert(0, json!(scrape::CUSTOM));
    v["libro"] = Value::Object(b);
    Ok(v)
}

fn catalogues_by_code(web: &dyn Fetch, code: &str, keys: &Keys) -> Res<Value> {
    let ean = isbn::normalize_ean(code);
    let short = ean.as_ref().map(|e| e.trim_start_matches('0').to_string());
    let mut failed = None;
    if let Some(t) = &keys.discogs {
        let q = match &short { Some(e) => format!("barcode={e}"), None => format!("catno={}", enc(text::trim(code))) };
        let hit = discogs(web, &format!("/database/search?type=release&per_page=1&{q}"), t).and_then(|d| match d.as_ref().and_then(|d| d["results"][0]["id"].as_i64()) {
            Some(i) => discogs(web, &format!("/releases/{i}"), t),
            None => Ok(None),
        });
        match hit {
            Ok(Some(r)) => if let Some(mut b) = from_discogs(&r) {
                if let Some(e) = &ean { b.insert("ean".into(), json!(e)); }
                return answer(web, Some(b), "Discogs");
            },
            Ok(None) => {}
            Err(e) => failed = Some(e),
        }
    }
    let q = match (&ean, &short) {
        (Some(e), Some(n)) => format!("barcode:{e} OR barcode:{n} OR barcode:0{n}"),
        _ => format!("catno:\"{}\"", text::trim(code).replace(['"', '\\'], "")),
    };
    let first = get_json(web, &format!("{MB}?query={}&limit=1&fmt=json", enc(&q)), None).map_err(down).and_then(|d| match s(&d.unwrap_or_default()["releases"][0]["id"]) {
        "" => Err(none()),
        id => by_ref(web, &format!("musicbrainz:{id}"), keys),
    });
    // MusicBrainz is often too busy to answer
    let mut v = match (first, &ean) {
        (Ok(v), _) => v,
        (Err(e), Some(n)) => match get_json(web, &format!("{DZ}/album/upc:{n}"), None).ok().flatten().as_ref().and_then(from_deezer) {
            Some(b) => answer(web, Some(b), "Deezer")?,
            None => return Err(failed.map(down).unwrap_or(e)),
        },
        (Err(e), None) => return Err(failed.map(down).unwrap_or(e)),
    };
    if let Some(e) = ean { v["libro"]["ean"] = json!(e); }
    Ok(v)
}

/// One result of `search`, in full.
pub fn by_ref(web: &dyn Fetch, r: &str, keys: &Keys) -> Res<Value> {
    match r.split_once(':') {
        Some(("discogs", i)) if re!(r"\A\d{1,12}\z").is_match(i) => {
            let t = keys.discogs.as_deref().ok_or_else(none)?;
            answer(web, discogs(web, &format!("/releases/{i}"), t).map_err(down)?.as_ref().and_then(from_discogs), "Discogs")
        }
        Some(("musicbrainz", i)) if re!(r"\A[0-9a-f-]{36}\z").is_match(i) => answer(web, get_json(web, &format!("{MB}/{i}?inc=artists+labels+recordings+release-groups+genres&fmt=json"), None).map_err(down)?.as_ref().and_then(from_musicbrainz), "MusicBrainz"),
        Some(("deezer", i)) if re!(r"\A\d{1,15}\z").is_match(i) => answer(web, get_json(web, &format!("{DZ}/album/{i}"), None).map_err(down)?.as_ref().and_then(from_deezer), "Deezer"),
        Some(("bgg", i)) if services::number("bgg",i).as_deref()==Some(i) => answer(web, crate::bgg::read(web,i,keys.bgg.as_deref().ok_or_else(none)?).map_err(down)?, "BoardGameGeek"),
        Some(("wikidata", i)) if re!(r"\AQ\d{1,12}\z").is_match(i) => {
            let mut item=answer(web, film(web, i, if keys.lingua.is_empty() { "it" } else { &keys.lingua }).map_err(down)?, "Wikidata")?;
            if let (Some(key),Some(id))=(keys.bgg.as_deref(),item["libro"]["identificatori"]["bgg"].as_str()){
                if let Ok(Some(game))=crate::bgg::read(web,id,key){
                    let book=item["libro"].as_object_mut().unwrap();
                    for (k,v) in game{
                        if k=="extra"{crate::metadata::merge(book,&v);}
                        else{book.entry(k).or_insert(v);}
                    }
                    item["fonti"]=json!(["Wikidata","BoardGameGeek"]);
                }
            }
            Ok(item)
        },
        Some(("europeana", i)) => {
            let t = keys.europeana.as_deref().ok_or_else(none)?;
            answer(web, crate::europeana::one(web, i, t).map_err(down)?, "Europeana")
        }
        Some(("tmdb", i)) if services::number("tmdb", i).is_some() => {
            let t = keys.tmdb.as_deref().ok_or_else(none)?;
            answer(web, film_of_tmdb(web, i, if keys.lingua.is_empty() { "it" } else { &keys.lingua }, t).map_err(down)?, "TMDB")
        }
        Some(("comicvine", i)) if services::number("comicvine", i).as_deref() == Some(i) => answer(web, comicvine::one(web, i, keys.comicvine.as_deref().ok_or_else(none)?).map_err(down)?, "Comic Vine"),
        _ => Err(none()),
    }
}

/// The same item asked by the number already written down: there is no edition to guess.
/// A catalogue that cannot answer now is an error, not an item without a number.
pub fn by_number(web: &dyn Fetch, numbers: &Value, keys: &Keys) -> Res<Option<Value>> {
    let mut busy = None;
    for (k, r) in [("tmdb", "tmdb"), ("discogs_release", "discogs"), ("mb_release", "musicbrainz"), ("comicvine", "comicvine"), ("wikidata", "wikidata"), ("bgg", "bgg")] {
        let Some(n) = numbers[k].as_str() else { continue };
        match by_ref(web, &format!("{r}:{n}"), keys) {
            Ok(v) => return Ok(Some(v)),
            Err(e) if e.status == 404 => {}
            Err(e) => { busy.get_or_insert(e); }
        }
    }
    busy.map_or(Ok(None), Err)
}

/// Whether this kind has catalogues of its own here; a comic has one only for who has the key, and else is a book like others.
pub fn searched(kind: &str, keys: &Keys) -> bool { ["disco", "dvd", "videogioco", "gioco"].contains(&kind) || (kind == "fumetto" && keys.comicvine.is_some()) }

/// Puts the item itself before its covers: whoever searches for a title alone finds many artists under it,
/// and the one with the most editions is the one everybody means. Ties keep the order of the catalogue.
fn nearest_first(q: &str, out: &mut [Value]) {
    const COPIES: [&str; 12] = ["tribute", "karaoke", "cover", "covers", "covered", "lullaby", "renditions", "originally", "performed", "instrumental", "tributo", "hommage"];
    const SMALL: [&str; 12] = ["the", "a", "an", "il", "lo", "la", "le", "les", "der", "die", "das", "and"];
    let words = |t: &str| -> Vec<String> { text::fold(t).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect() };
    let asked = words(q);
    let extra = |t: &str| words(t).into_iter().filter(|w| !asked.contains(w) && !SMALL.contains(&w.as_str())).collect::<Vec<_>>();
    let work = |x: &Value| (words(s(&x["autore"])), words(s(&x["titolo"])).into_iter().filter(|w| asked.contains(w)).collect::<Vec<_>>());
    let all: Vec<_> = out.iter().map(work).collect();
    // the artist counts only when some of the words were for him: half of his name, and not a word of the title
    let named = |x: &Value| {
        let (who, title) = (words(s(&x["autore"])).into_iter().filter(|w| !SMALL.contains(&w.as_str())).collect::<Vec<_>>(), words(s(&x["titolo"])));
        let said = who.iter().filter(|w| asked.contains(w) && !title.contains(w)).count();
        said > 0 && said * 2 >= who.len()
    };
    let mut keyed: Vec<_> = out.iter().zip(&all).map(|(x, w)| {
        let (title, who) = (extra(s(&x["titolo"])), extra(s(&x["autore"])));
        let copy = title.iter().chain(&who).any(|w| COPIES.contains(&w.as_str()));
        let any = out.iter().any(&named);
        let named = named(x);
        let editions = all.iter().filter(|o| o.0 == w.0 && o.1 == w.1).count();
        ((copy, any && !named, title.len() + if named { who.len() } else { 0 }, std::cmp::Reverse(editions)), x.clone())
    }).collect();
    keyed.sort_by_key(|k| k.0);
    for (to, (_, x)) in out.iter_mut().zip(keyed) { *to = x; }
}

pub fn search(web: &dyn Fetch, kind: &str, q: &str, keys: &Keys) -> Res<Value> {
    let q = text::collapse(&q.replace(['"', '\\', '*', '?', ':', '(', ')', '[', ']', '/', '!', '~', '^', '{', '}'], " "));
    if q.chars().count() < 2 {
        return Err(Error::new(422, "Scrivi almeno due lettere."));
    }
    let l = if keys.lingua.is_empty() { "it" } else { keys.lingua.as_str() };
    if let (true, Some(k)) = (kind == "fumetto", &keys.comicvine) { return Ok(json!({ "items": comicvine::search(web, &q, k).map_err(down)? })); }
    if ["dvd", "videogioco", "gioco"].contains(&kind) {
        let mut warn = Value::Null;
        if let Some(t) = keys.tmdb.as_ref().filter(|_| kind == "dvd") {
            match tmdb::search(web, &q, l, t) {
                Ok(v) if !v.is_empty() => return Ok(json!({ "items": v })),
                Err(e) if e == "tmdb" => warn = json!("TMDB rifiuta la chiave: controllala nelle impostazioni."),
                _ => {}
            }
        }
        // films, series, short, animated and documentary films
        const FILMS: [&str; 8] = ["Q11424", "Q5398426", "Q24862", "Q202866", "Q93204", "Q506240", "Q29168811", "Q1259759"];
        let what = match kind { "videogioco" => &VIDEO_GAMES[..], "gioco" => &TABLE_GAMES, _ => &FILMS };
        let what = what.iter().map(|k| format!("P31={k}")).collect::<Vec<_>>().join("|");
        let d = wikidata(web, &format!("query&list=search&srlimit=12&srsearch={}", enc(&format!("{q} haswbstatement:{what}")))).map_err(down)?;
        let found: Vec<String> = list(&d["query"]["search"]).map(|x| s(&x["title"]).to_string()).filter(|i| i.starts_with('Q')).collect();
        let e = entities(web, &found, "labels%7Cclaims", l).map_err(down)?;
        let maker = |i: &str| ["P57", "P287", "P178"].iter().skip(usize::from(kind != "dvd")).find_map(|p| ids(&e[i], p).into_iter().next());
        let by: Vec<String> = found.iter().filter_map(|i| maker(i)).collect();
        let names = entities(web, &by, "labels", l).map_err(down)?;
        return Ok(json!({ "avviso": warn, "items": found.iter().filter(|i| !label(&e[*i], l).is_empty()).map(|i| json!({ "rif": format!("wikidata:{i}"), "titolo": label(&e[i], l), "autore": maker(i).map(|d| label(&names[&d], l)), "anno": first_year(&e[i]), "fonte": "Wikidata" })).collect::<Vec<_>>() }));
    }
    let (mut out, mut failed) = (vec![], None);
    if let Some(t) = &keys.discogs {
        match discogs(web, &format!("/database/search?type=release&per_page=15&q={}", enc(&q)), t) {
            Ok(d) => for x in list(&d.unwrap_or_default()["results"]) {
                let (who, title) = s(&x["title"]).split_once(" - ").unwrap_or(("", s(&x["title"])));
                out.push(json!({ "rif": format!("discogs:{}", x["id"]), "titolo": title, "autore": plain(who), "editore": x["label"][0], "anno": s(&x["year"]).parse::<i64>().ok(), "formato": list(&x["format"]).map(s).collect::<Vec<_>>().join(", "), "paese": x["country"], "numero_catalogo": x["catno"], "fonte": "Discogs" }));
            },
            Err(e) => failed = Some(e),
        }
    }
    if out.is_empty() {
        // every word somewhere, in the title or in the artist; any of them only when that finds nothing
        let ask = |q: &str| get_json(web, &format!("{MB}?query={}&limit=15&fmt=json", enc(q)), None).map(|d| d.unwrap_or_default()["releases"].take());
        let all: Vec<String> = q.split(' ').filter(|w| w.chars().any(char::is_alphanumeric)).map(|w| format!("+\"{w}\"")).collect();
        match ask(&all.join(" ")).and_then(|r| if r.as_array().is_none_or(|r| r.is_empty()) { ask(&q) } else { Ok(r) }) {
            Ok(d) => for x in list(&d) {
                out.push(json!({ "rif": format!("musicbrainz:{}", s(&x["id"])), "titolo": x["title"], "autore": mb_artists(x).collect::<Vec<_>>().join(", "), "editore": x["label-info"][0]["label"]["name"], "anno": year(s(&x["date"])), "formato": mb_format(x), "paese": x["country"], "numero_catalogo": x["label-info"][0]["catalog-number"], "fonte": "MusicBrainz" }));
            },
            Err(e) => match get_json(web, &format!("{DZ}/search/album?q={}&limit=15", enc(&q)), None) {
                Ok(Some(d)) if d["data"].is_array() => for x in list(&d["data"]) {
                    out.push(json!({ "rif": format!("deezer:{}", x["id"]), "titolo": x["title"], "autore": x["artist"]["name"], "fonte": "Deezer" }));
                },
                _ => return Err(down(failed.unwrap_or(e))),
            },
        }
    }
    nearest_first(&q, &mut out);
    Ok(json!({ "items": out, "avviso": failed.filter(|e| e == "token").map(|_| "Discogs rifiuta il token: controllalo nelle impostazioni.") }))
}
