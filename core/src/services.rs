//! The services on the internet, in one place: where they answer, how often they may be asked, which
//! key they want and whether the person has turned them off. And the numbers and votes that come from them.
use crate::{scrape::{Fetch, Key, Page}, Error, Res};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::sync::Arc;

pub struct Service {
    pub id: &'static str,
    pub hosts: &'static [&'static str],
    /// The setting that holds its key, for the services that want one.
    pub key: Option<&'static str>,
    /// Milliseconds between one request and the next.
    pub pause: u64,
}
const fn free(id: &'static str, hosts: &'static [&'static str]) -> Service { Service { id, hosts, key: None, pause: 0 } }

pub const ALL: [Service; 22] = [
    Service { id: "librarything", hosts: &["www.librarything.com"], key: Some("librarything_key"), pause: 1100 },
    Service { id: "bgg", hosts: &["boardgamegeek.com"], key: Some("bgg_token"), pause: 5000 },
    // Its host is chosen by the owner. Withholding the endpoint stops the lookup.
    Service { id: "custom", hosts: &[], key: Some("custom_url"), pause: 0 },
    free("sbn", &["opac.sbn.it"]),
    free("openlibrary", &["openlibrary.org", "covers.openlibrary.org"]),
    Service { id: "google", hosts: &["www.googleapis.com"], key: Some("google_key"), pause: 0 },
    free("bnf", &["catalogue.bnf.fr"]),
    free("dnb", &["services.dnb.de"]),
    free("libris", &["libris.kb.se"]),
    free("loc", &["lx2.loc.gov"]),
    free("bibsys", &["bibsys.alma.exlibrisgroup.com"]),
    free("k10plus", &["sru.k10plus.de"]),
    free("goodreads", &["www.goodreads.com"]),
    free("amazon", &["images-eu.ssl-images-amazon.com"]),
    Service { id: "discogs", hosts: &["api.discogs.com"], key: Some("discogs_token"), pause: 1100 },
    Service { id: "musicbrainz", hosts: &["musicbrainz.org", "coverartarchive.org"], key: None, pause: 1100 },
    free("deezer", &["api.deezer.com"]),
    Service { id: "tmdb", hosts: &["api.themoviedb.org"], key: Some("tmdb_key"), pause: 50 },
    free("wikidata", &["www.wikidata.org", "query.wikidata.org", "wikipedia.org", "wikimedia.org"]),
    Service { id: "omdb", hosts: &["www.omdbapi.com"], key: Some("omdb_key"), pause: 200 },
    Service { id: "comicvine", hosts: &["comicvine.gamespot.com"], key: Some("comicvine_key"), pause: 1100 },
    Service { id: "europeana", hosts: &["api.europeana.eu"], key: Some("europeana_key"), pause: 200 },
];
/// The setting with the services turned off, by name, separated by commas.
pub const OFF: &str = "servizi_spenti";

fn of_host(host: &str) -> Option<&'static Service> {
    ALL.iter().find(|s| s.hosts.iter().any(|h| host == *h || host.strip_suffix(h).is_some_and(|x| x.ends_with('.'))))
}
pub fn pause(host: &str) -> u64 { of_host(host).map_or(0, |s| s.pause) }

/// Only names that exist, each once.
pub fn clean(off: &str) -> String {
    ALL.iter().map(|s| s.id).filter(|i| off.split(',').any(|o| o.trim() == *i)).collect::<Vec<_>>().join(",")
}
pub fn is_off(off: &str, id: &str) -> bool { off.split(',').any(|o| o == id) }

/// The network without the services turned off: they are not asked, and it is as if they knew nothing.
pub struct Chosen { pub web: Arc<dyn Fetch>, pub off: String }
impl Chosen {
    fn closed(&self, url: &str) -> bool {
        !self.off.is_empty() && url::Url::parse(url).ok().and_then(|u| u.host_str().and_then(of_host)).is_some_and(|s| is_off(&self.off, s.id))
    }
}
impl Fetch for Chosen {
    fn get(&self, url: &str, key: Key) -> Result<Page, String> {
        if self.closed(url) { Ok(Page { status: 404, bytes: vec![] }) } else { self.web.get(url, key) }
    }
    fn get_within(&self, url: &str, key: Key, secs: u64) -> Result<Page, String> {
        if self.closed(url) { Ok(Page { status: 404, bytes: vec![] }) } else { self.web.get_within(url, key, secs) }
    }
}

// ---- the number an item has elsewhere --------------------------------------

struct Site { id: &'static str, name: &'static str, page: &'static str, tail: &'static str, before: &'static str, form: &'static str }
const UUID: &str = "[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}";
/// `page` + number + `tail` is the page of the item; `before` recognises the number in an address somebody pasted.
const SITES: [Site; 18] = [
    Site { id: "imdb", name: "IMDb", page: "https://www.imdb.com/title/", tail: "/", before: r"imdb\.com/(?:[a-z]{2}/)?title/", form: r"tt\d{7,10}" },
    Site { id: "rotten", name: "Rotten Tomatoes", page: "https://www.rottentomatoes.com/", tail: "", before: r"rottentomatoes\.com/", form: r"(?:m|tv)/[\w-]+(?:/s\d{1,3})?" },
    Site { id: "metacritic", name: "Metacritic", page: "https://www.metacritic.com/", tail: "/", before: r"metacritic\.com/", form: r"(?:movie|tv)/[\w!+.-]+" },
    Site { id: "letterboxd", name: "Letterboxd", page: "https://letterboxd.com/film/", tail: "/", before: r"letterboxd\.com/film/", form: r"[\w-]+" },
    Site { id: "tmdb", name: "TMDB", page: "https://www.themoviedb.org/", tail: "", before: r"themoviedb\.org/", form: r"(?:movie|tv)/\d{1,9}" },
    Site { id: "discogs_release", name: "Discogs", page: "https://www.discogs.com/release/", tail: "", before: r"discogs\.com/(?:[a-z]{2}/)?release/", form: r"\d{1,12}" },
    Site { id: "discogs_master", name: "Discogs (tutte le edizioni)", page: "https://www.discogs.com/master/", tail: "", before: r"discogs\.com/(?:[a-z]{2}/)?master/", form: r"\d{1,12}" },
    Site { id: "mb_release", name: "MusicBrainz", page: "https://musicbrainz.org/release/", tail: "", before: r"musicbrainz\.org/release/", form: UUID },
    Site { id: "mb_gruppo", name: "MusicBrainz (tutte le edizioni)", page: "https://musicbrainz.org/release-group/", tail: "", before: r"musicbrainz\.org/release-group/", form: UUID },
    Site { id: "comicvine", name: "Comic Vine", page: "https://comicvine.gamespot.com/issue/", tail: "/", before: r"comicvine\.gamespot\.com/(?:[^/]+/)?", form: r"4000-\d{1,9}" },
    Site { id: "bgg", name: "BoardGameGeek", page: "https://boardgamegeek.com/boardgame/", tail: "", before: r"boardgamegeek\.com/boardgame/", form: r"\d{1,9}" },
    Site { id: "ol_opera", name: "Open Library", page: "https://openlibrary.org/works/", tail: "", before: r"openlibrary\.org/works/", form: r"OL\d{1,12}W" },
    Site { id: "goodreads", name: "Goodreads", page: "https://www.goodreads.com/book/show/", tail: "", before: r"goodreads\.com/(?:[a-z]{2}/)?book/show/", form: r"\d{1,12}" },
    Site { id: "worldcat", name: "WorldCat", page: "https://search.worldcat.org/title/", tail: "", before: r"worldcat\.org/(?:[\w%-]+/)*", form: r"\d{1,14}" },
    Site { id: "librarything", name: "LibraryThing", page: "https://www.librarything.com/work/", tail: "", before: r"librarything\.[a-z.]{2,6}/work/", form: r"\d{1,12}" },
    Site { id: "google_books", name: "Google Books", page: "https://books.google.com/books?id=", tail: "", before: r"google\.[a-z.]{2,6}/books(?:/edition/[^/?#]*/|[^?#]*\?(?:[^#]*&)?id=)", form: r"[\w-]{12}" },
    Site { id: "wikidata", name: "Wikidata", page: "https://www.wikidata.org/wiki/", tail: "", before: r"wikidata\.org/wiki/", form: r"Q\d{1,12}" },
    // on a server of the owner: where, only jellyfin.rs knows
    Site { id: "jellyfin", name: "Jellyfin", page: "", tail: "", before: r"/web/[^#]*#!?/details[^?]*\?(?:[^#]*&)?id=", form: "[0-9a-f]{32}" },
];

/// The number, from the number itself or from the address of its page.
pub fn number(site: &str, typed: &str) -> Option<String> {
    let (s, v) = (SITES.iter().find(|s| s.id == site)?, typed.trim());
    // an address may go on with a slug: "movie/439-la-dolce-vita"
    [format!(r"\A({})\z", s.form), format!(r"{}({})(?:[/?#.&-]|$)", s.before, s.form)].iter().find_map(|r| regex::Regex::new(r).ok()?.captures(v).map(|m| m[1].to_string()))
}

/// The numbers an item does not have yet.
pub fn missing(have: &Value, new: &Value) -> Value {
    Value::Object(new.as_object().into_iter().flatten().filter(|(k, _)| have[k.as_str()].is_null()).map(|(k, v)| (k.clone(), v.clone())).collect())
}
/// Writes the numbers given; an empty one is taken away, one not named stays.
pub fn save_numbers(c: &Connection, id: i64, all: &Value) -> Res<()> {
    for (k, v) in all.as_object().into_iter().flatten() {
        let wrong = || Error::new(422, "Numero non valido: incolla l'indirizzo della pagina.").with(json!({ "field": format!("id_{k}") }));
        if !SITES.iter().any(|s| s.id == k) { return Err(wrong()); }
        let was: Option<String> = numbers(c, id)?[k].as_str().map(String::from);
        let new = match v.as_str().map(str::trim).unwrap_or("") { "" => None, t => Some(number(k, t).ok_or_else(wrong)?) };
        if was == new { continue; }
        match &new {
            Some(n) => c.execute("INSERT INTO main.identificatori (libro_id, schema, valore) VALUES (?, ?, ?) ON CONFLICT DO UPDATE SET valore = excluded.valore", params![id, k, n])?,
            None => c.execute("DELETE FROM main.identificatori WHERE libro_id = ? AND schema = ?", params![id, k])?,
        };
        // the votes were those of another film
        if k == "imdb" && was.is_some() { c.execute("DELETE FROM main.valutazioni WHERE libro_id = ?", [id])?; }
    }
    Ok(())
}
pub fn numbers(c: &Connection, id: i64) -> Res<Value> {
    let mut v = json!({});
    for r in crate::catalog::rows(c, "SELECT schema, valore FROM identificatori WHERE libro_id = ?", &[rusqlite::types::Value::Integer(id)])? {
        v[r["schema"].as_str().unwrap_or("")] = r["valore"].clone();
    }
    Ok(v)
}
/// Where a site of books answers to an ISBN: the page of an item nobody has written the number of.
fn by_isbn(site: &str) -> Option<&'static str> {
    Some(match site {
        "goodreads" => "https://www.goodreads.com/book/isbn/",
        "worldcat" => "https://search.worldcat.org/search?q=bn%3A",
        "librarything" => "https://www.librarything.com/isbn/",
        "google_books" => "https://books.google.com/books?vid=ISBN",
        _ => return None,
    })
}
/// The pages of the item on the other sites: from its number there, else from its ISBN.
pub fn links(numbers: &Value, isbn: Option<&str>) -> Vec<Value> {
    SITES.iter().filter(|s| s.id != "jellyfin").filter_map(|s| {
        let url = match numbers[s.id].as_str() { Some(n) => format!("{}{n}{}", s.page, s.tail), None => format!("{}{}", by_isbn(s.id)?, isbn?) };
        Some(json!({ "schema": s.id, "nome": s.name, "url": url }))
    }).collect()
}

// ---- votes -----------------------------------------------------------------

pub struct Vote { pub from: &'static str, pub value: f64, pub scale: f64, pub count: Option<i64> }

pub fn votes(c: &Connection, id: i64) -> Res<Vec<Value>> {
    crate::catalog::rows(c, "SELECT fonte, valore, scala, voti, letto_il FROM valutazioni WHERE libro_id = ? ORDER BY CASE fonte WHEN 'imdb' THEN 0 WHEN 'rotten' THEN 1 ELSE 2 END", &[rusqlite::types::Value::Integer(id)])
}
/// The votes read today take the place of those of before.
pub fn save_votes(c: &Connection, id: i64, all: &[Vote]) -> Res<()> {
    c.execute("DELETE FROM main.valutazioni WHERE libro_id = ?", [id])?;
    for v in all {
        c.execute("INSERT INTO main.valutazioni (libro_id, fonte, valore, scala, voti, letto_il) VALUES (?, ?, ?, ?, ?, ?)", params![id, v.from, v.value, v.scale, v.count, crate::catalog::today()])?;
    }
    Ok(())
}

const OMDB: &str = "https://www.omdbapi.com/";

/// What OMDb says of a film: an error of its own comes inside an answer that may look good.
fn omdb(web: &dyn Fetch, imdb: &str, key: &str) -> Result<Option<Value>, String> {
    let p = web.get(&format!("{OMDB}?i={imdb}"), Some(("?apikey", key)))?;
    let v: Value = serde_json::from_slice(&p.bytes).unwrap_or(Value::Null);
    if p.status == 200 && v["Response"] == "True" { return Ok(Some(v)); }
    let e = v["Error"].as_str().unwrap_or("").to_lowercase();
    if e.contains("limit") { Err("limit".into()) } else if e.contains("key") || p.status == 401 { Err("key".into()) } else if p.status == 200 || p.status == 404 { Ok(None) } else { Err(format!("HTTP {}", p.status)) }
}
pub fn omdb_state(web: &dyn Fetch, key: &str) -> &'static str {
    match omdb(web, "tt0111161", key) {
        Ok(Some(_)) => "ok",
        Err(e) if e == "key" => "rifiutato",
        // the key is good, only its questions of today are over
        Err(e) if e == "limit" => "finito",
        _ => "muto",
    }
}
pub fn read_votes(web: &dyn Fetch, imdb: &str, key: &str) -> Res<Vec<Vote>> {
    let v = omdb(web, imdb, key).map_err(|e| match e.as_str() {
        "limit" => Error::new(429, "Per oggi OMDb ha finito le richieste gratuite: riprova domani.").with(json!({ "finito": true })),
        "key" => Error::new(502, "OMDb rifiuta la chiave: controllala nelle impostazioni."),
        _ => Error::new(502, "OMDb ora non risponde: riprova più tardi.").with(json!(e)),
    })?.ok_or_else(|| Error::new(404, "OMDb non conosce questo film."))?;
    let count = v["imdbVotes"].as_str().and_then(|n| n.replace([',', '.'], "").parse().ok());
    let read = |x: &Value| -> Option<Vote> {
        let from = match x["Source"].as_str()? { "Internet Movie Database" => "imdb", "Rotten Tomatoes" => "rotten", "Metacritic" => "metacritic", _ => return None };
        let t = x["Value"].as_str()?;
        let (value, scale) = match t.strip_suffix('%') { Some(n) => (n.parse().ok()?, 100.0), None => { let (a, b) = t.split_once('/')?; (a.trim().parse().ok()?, b.trim().parse().ok()?) } };
        Some(Vote { from, value, scale, count: count.filter(|_| from == "imdb") }).filter(|v: &Vote| v.scale > 0.0 && (0.0..=v.scale).contains(&v.value))
    };
    Ok(v["Ratings"].as_array().into_iter().flatten().filter_map(read).collect())
}
