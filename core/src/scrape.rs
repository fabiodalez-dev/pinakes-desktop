//! Book data from public catalogues. The library only ever makes outgoing requests, and only
//! when asked to look something up.
use crate::{isbn, lang, names, text, Error, Res};
use serde_json::{json, Map, Value};
use std::{collections::HashMap, io::Read, net::IpAddr, path::PathBuf, sync::Mutex, time::{Duration, Instant}};
use ureq::unversioned::{resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver}, transport::{DefaultConnector, NextTimeout}};

pub struct Page {
    pub status: u16,
    pub bytes: Vec<u8>,
}

pub type Key<'a> = Option<(&'a str, &'a str)>;

pub trait Fetch: Send + Sync {
    /// `key` is a header (name, value) for services that want one. A name that begins with "?" is a piece of the
    /// query. The LibraryThing lightweight API requires a path segment instead.
    /// Both are set in Web only when the request leaves the computer.
    fn get(&self, url: &str, key: Key) -> Result<Page, String>;
    /// The same, waiting for as many seconds as said: a server of one's own may be slow.
    fn get_within(&self, url: &str, key: Key, _secs: u64) -> Result<Page, String> {
        self.get(url, key)
    }
    /// Somebody has answered in full: whoever is still silent is not waited for much longer.
    fn enough(&self) {}
    /// What is asked from here on has all its time again.
    fn afresh(&self) {}
}

/// The same catalogues for a person who is waiting: once one of them has given a complete record,
/// the others have a few seconds to add what they know.
pub struct Hurried { web: std::sync::Arc<dyn Fetch>, grace: Duration, until: Mutex<Option<Instant>> }

impl Hurried {
    pub fn new(web: std::sync::Arc<dyn Fetch>, grace: Duration) -> Self { Hurried { web, grace, until: Mutex::default() } }

    fn wait(&self, ask: impl FnOnce(&dyn Fetch) -> Result<Page, String> + Send + 'static) -> Result<Page, String> {
        let (tx, rx) = std::sync::mpsc::channel();
        let web = self.web.clone();
        std::thread::spawn(move || { let _ = tx.send(ask(&*web)); });
        loop {
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(r) => return r,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Err("internal".into()),
                Err(_) if self.until.lock().unwrap().is_some_and(|t| Instant::now() > t) => return Err("slow".into()),
                Err(_) => {}
            }
        }
    }
}

impl Fetch for Hurried {
    fn get(&self, url: &str, key: Key) -> Result<Page, String> {
        let (u, k) = (url.to_string(), key.map(|(a, b)| (a.to_string(), b.to_string())));
        self.wait(move |w| w.get(&u, k.as_ref().map(|(a, b)| (a.as_str(), b.as_str()))))
    }
    fn get_within(&self, url: &str, key: Key, secs: u64) -> Result<Page, String> {
        let (u, k) = (url.to_string(), key.map(|(a, b)| (a.to_string(), b.to_string())));
        self.wait(move |w| w.get_within(&u, k.as_ref().map(|(a, b)| (a.as_str(), b.as_str())), secs))
    }
    fn enough(&self) { self.until.lock().unwrap().get_or_insert(Instant::now() + self.grace); }
    fn afresh(&self) { *self.until.lock().unwrap() = None; }
}

pub const UA: &str = concat!("PinakesDesktop/", env!("CARGO_PKG_VERSION"), " (https://github.com/fabiodalez-dev/Pinakes)");
const MAX: u64 = 10 * 1024 * 1024;

pub struct Web(ureq::Agent, Mutex<HashMap<String, Instant>>);

impl Web {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        let c = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(12)))
            .timeout_connect(Some(Duration::from_secs(5)))
            .max_redirects(0)
            .http_status_as_error(false)
            .user_agent(UA)
            .build();
        Web(ureq::Agent::with_parts(c, DefaultConnector::default(), PublicOnly(DefaultResolver::default())), Mutex::default())
    }

    fn fetch(&self, target: &str, key: Key, secs: Option<u64>) -> Result<Page, String> {
        walk(target, key, &mut |u, turn| {
            self.wait_turn(u.host_str().unwrap_or(""));
            let mut to = u.clone();
            if let Some((n, k)) = key.and_then(|(n, k)| Some((n.strip_prefix('?')?, k))) { to.query_pairs_mut().append_pair(n, k); }
            // The Lightweight APIs require a path token. Keep it out of the request
            // identifier, fixture filenames, redirects and errors.
            if let Some(("@librarything", token)) = key {
                if turn != 0 || to.host_str() != Some("www.librarything.com") || !to.path().starts_with("/api/_/thing") { return Err("redirect not allowed".into()); }
                to.set_path(&to.path().replacen("/api/_/", &format!("/api/{token}/"), 1));
            }
            let mut rq = self.0.get(to.as_str()).header("Accept", "application/json, application/xml, image/*;q=0.9, */*;q=0.5").header("Accept-Language", "it-IT,it;q=0.9,en;q=0.6");
            if let Some(n) = secs {
                rq = rq.config().timeout_global(Some(Duration::from_secs(n))).build();
            }
            if let Some((n, k)) = key.filter(|k| !k.0.starts_with('?') && k.0 != "@librarything") { rq = rq.header(n, k); }
            let mut r = rq.call().map_err(|e| match key { Some((_, k)) => e.to_string().replace(k, "…"), None => e.to_string() })?;
            let status = r.status().as_u16();
            // MusicBrainz says "busy" now and then, and is not a moment later
            if status == 503 && turn < 2 && u.host_str() == Some("musicbrainz.org") {
                std::thread::sleep(Duration::from_secs(1));
                return Ok(Step::On(u.to_string()));
            }
            if (300..400).contains(&status) {
                return Ok(Step::On(r.headers().get("location").and_then(|l| l.to_str().ok()).ok_or("redirect")?.into()));
            }
            let mut bytes = vec![];
            r.body_mut().as_reader().take(MAX + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            if bytes.len() as u64 > MAX {
                return Err("too large".into());
            }
            Ok(Step::Page(Page { status, bytes }))
        })
    }

    /// The services that ask for a pause between two requests get it, however many books are waiting.
    fn wait_turn(&self, host: &str) {
        let pause = crate::services::pause(host);
        if pause == 0 {
            return;
        }
        let at = {
            let mut m = self.1.lock().unwrap_or_else(|e| e.into_inner());
            let now = Instant::now();
            let at = m.get(host).map(|t| *t + Duration::from_millis(pause)).filter(|t| *t > now).unwrap_or(now);
            m.insert(host.into(), at);
            at
        };
        std::thread::sleep(at.saturating_duration_since(Instant::now()));
    }
}

/// Refuses names that lead inside the home network. It sits where the connection takes its
/// address from, so the address checked is the address used. One private record is enough to refuse.
#[derive(Debug)]
struct PublicOnly(DefaultResolver);

impl Resolver for PublicOnly {
    fn resolve(&self, uri: &ureq::http::Uri, c: &ureq::config::Config, t: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let a = self.0.resolve(uri, c, t)?;
        if a.iter().all(|x| public(x.ip())) { Ok(a) } else { Err(ureq::Error::HostNotFound) }
    }
}

pub fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let o = v.octets();
            !(v.is_private() || v.is_loopback() || v.is_link_local() || v.is_unspecified() || v.is_broadcast() || v.is_multicast() || v.is_documentation()
                || o[0] == 0 || (o[0] == 100 && (64..128).contains(&o[1])) || (o[0] == 192 && o[1] == 0 && o[2] == 0) || (o[0] == 198 && (18..20).contains(&o[1])) || o[0] >= 240)
        }
        // an IPv6-only network reaches IPv4 hosts through this prefix: the real address is inside
        IpAddr::V6(v) if v.segments()[..6] == [0x64, 0xff9b, 0, 0, 0, 0] => { let o = v.octets(); public(IpAddr::V4([o[12], o[13], o[14], o[15]].into())) }
        IpAddr::V6(v) => match v.to_ipv4_mapped() {
            Some(m) => public(IpAddr::V4(m)),
            None => !(v.is_loopback() || v.is_unspecified() || v.is_multicast() || (v.segments()[0] & 0xfe00) == 0xfc00 || (v.segments()[0] & 0xff80) == 0xfe80 || v.segments()[0] == 0x2002 || v.segments()[..2] == [0x64, 0xff9b] || v.segments()[0] == 0x3fff || v.segments()[..2] == [0x2001, 0xdb8] || v.segments()[..6] == [0; 6]),
        },
    }
}

/// Only http(s) to a public address: a catalogue answer must not make this computer
/// read the router or another machine at home.
pub fn allowed(u: &url::Url) -> Result<(), String> {
    if !matches!(u.scheme(), "http" | "https") || !u.username().is_empty() || u.password().is_some() {
        return Err("url not allowed".into());
    }
    let port = u.port_or_known_default().unwrap_or(443);
    // the Library of Congress still answers on the old library port
    if port != 80 && port != 443 && !(port == 210 && u.host_str() == Some("lx2.loc.gov")) {
        return Err("port not allowed".into());
    }
    // literal addresses never pass through the resolver
    match u.host() {
        Some(url::Host::Ipv4(i)) if !public(i.into()) => Err("address not allowed".into()),
        Some(url::Host::Ipv6(i)) if !public(i.into()) => Err("address not allowed".into()),
        None => Err("url not allowed".into()),
        _ => Ok(()),
    }
}

impl Fetch for Web {
    fn get(&self, target: &str, key: Key) -> Result<Page, String> {
        self.fetch(target, key, None)
    }
    fn get_within(&self, target: &str, key: Key, secs: u64) -> Result<Page, String> {
        self.fetch(target, key, Some(secs))
    }
}

/// Answers recorded from the real services, for tests that must not depend on them.
pub struct Recorded(pub PathBuf);

/// File name of a recorded answer. Windows refuses "?" and ":" in names.
pub fn recorded_name(url: &str) -> String {
    let n: String = url.trim_start_matches("https://").trim_start_matches("http://").chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect();
    // file systems stop at 255 letters
    if n.len() <= 200 { n } else { format!("{}_{:08x}", &n[..180], n.bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32)) }
}

impl Fetch for Recorded {
    fn get(&self, url: &str, _: Key) -> Result<Page, String> {
        match std::fs::read(self.0.join(recorded_name(url))) {
            Ok(bytes) => Ok(Page { status: 200, bytes }),
            Err(_) => Ok(Page { status: 404, bytes: vec![] }),
        }
    }
}

/// Asks the real catalogues and keeps every good answer in a folder, ready for `Recorded`.
/// Keep credentials out of filenames and skip responses that may echo them.
pub struct Recording(pub Box<dyn Fetch>, pub PathBuf);

impl Recording {
    fn keep(&self, url: &str, r: Result<Page, String>) -> Result<Page, String> {
        // Talpa can echo a personal token even in a successful response.
        if url.starts_with("https://www.librarything.com/api/") { return r; }
        if let Ok(p) = &r {
            if p.status == 200 {
                let _ = std::fs::create_dir_all(&self.1).and_then(|_| std::fs::write(self.1.join(recorded_name(url)), &p.bytes));
            }
        }
        r
    }
}

impl Fetch for Recording {
    fn get(&self, url: &str, key: Key) -> Result<Page, String> {
        self.keep(url, self.0.get(url, key))
    }
    fn get_within(&self, url: &str, key: Key, secs: u64) -> Result<Page, String> {
        self.keep(url, self.0.get_within(url, key, secs))
    }
}

pub(crate) type Book = Map<String, Value>;

pub(crate) fn put(b: &mut Book, k: &str, v: impl Into<Value>) {
    let v = match v.into() {
        Value::String(s) => {
            let s = if k == "descrizione" { text::html_to_plain(&s) } else { text::normalize_scraped(&s) };
            if s.is_empty() { return }
            // the longest title Pinakes on the web can hold
            Value::String(if k == "titolo" { s.chars().take(255).collect() } else { s })
        }
        v => v,
    };
    if !v.is_null() && !b.contains_key(k) {
        b.insert(k.into(), v);
    }
}

pub(crate) fn person(b: &mut Book, name: &str, role: &str) {
    let n = text::normalize_scraped(name);
    let n = n.trim_matches([',', ' ']);
    // a closing full stop belongs to the catalogue, unless it closes an initial
    let n = if re!(r"(^|[\s.])\p{Lu}\.$").is_match(n) { n } else { n.trim_end_matches(['.', ' ', ',']) };
    let n = names::unquoted(n);
    if n.is_empty() {
        return;
    }
    let list = b.entry("autori").or_insert(json!([])).as_array_mut().unwrap();
    if !list.iter().any(|a| names::same(a["nome"].as_str().unwrap_or(""), &n) && a["ruolo"] == role) {
        list.push(json!({ "nome": n, "ruolo": role }));
    }
}

fn year(s: &str) -> Option<i64> {
    re!(r"(?:^|[^0-9])(1[0-9]{3}|20[0-9]{2})(?:[^0-9]|$)").captures(s).and_then(|m| m[1].parse().ok())
}

/// False when a year and a date name two years: they are of two printings.
pub(crate) fn same_year(y: &Value, date: &Value) -> bool {
    y.as_i64().zip(date.as_str().and_then(year)).is_none_or(|(y, d)| y == d)
}

/// "Oscar" and "OSCAR." are one series.
pub(crate) fn same_series(a: &Value, b: &Value) -> bool {
    let name = |v: &Value| text::fold(v.as_str().unwrap_or("")).chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    !name(a).is_empty() && name(a) == name(b)
}

fn pages(s: &str) -> Option<i64> {
    re!(r"(?i)(\d+)\]?\s*(?:p\b|p\.|pages?|pag|s\b|s\.|seiten|sider)").captures(s).and_then(|m| m[1].parse().ok()).filter(|n| (1..20000).contains(n))
}

/// "Oscar ; 12" -> series and number
fn series(b: &mut Book, s: &str) {
    let s = text::normalize_scraped(s);
    let s = s.trim_matches(['(', ')', ' ', '.', ',']);
    match re!(r"^(.+?)\s*[;,]\s*(?:n\.|nr\.|no\.|vol\.|bd\.|band)?\s*(\d+[a-z]?)$").captures(s) {
        Some(m) => {
            put(b, "collana", m[1].trim());
            put(b, "numero_serie", &m[2]);
        }
        None => put(b, "collana", s.trim_end_matches([' ', ';'])),
    }
}

fn dewey(b: &mut Book, s: &str) {
    if let Some(m) = re!(r"^\s*(\d{3}(?:[./]\d+)*)").captures(s) {
        let c = m[1].replacen(['/', '.'], "\u{1}", 1).replace(['/', '.'], "").replace('\u{1}', ".");
        if crate::dewey::is_valid(&c) {
            put(b, "classificazione_dewey", c);
        }
    }
}

pub(crate) fn get_json(web: &dyn Fetch, url: &str, key: Key) -> Result<Option<Value>, String> {
    let p = web.get(url, key)?;
    match p.status {
        200 => serde_json::from_slice(&p.bytes).map(Some).map_err(|e| e.to_string()),
        404 => Ok(None),
        s => Err(format!("HTTP {s}")),
    }
}

pub(crate) fn enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

// ---- SBN, the Italian union catalogue --------------------------------------

fn sbn_title(b: &mut Book, t: &str) {
    let t = text::normalize_scraped(t);
    // ISBD: "Title : subtitle / responsibility"
    let head = t.split_once(" / ").map(|x| x.0).unwrap_or(&t);
    let (a, s) = head.split_once(" : ").unwrap_or((head, ""));
    put(b, "titolo", a.replace('*', "").trim());
    put(b, "sottotitolo", s.trim());
}

fn sbn_publication(b: &mut Book, p: &str) {
    let p = text::normalize_scraped(p);
    if let Some(y) = year(&p) {
        put(b, "anno_pubblicazione", y);
    }
    if let Some((place, rest)) = p.split_once(':') {
        put(b, "luogo_pubblicazione", text::clean_place(place.split([';', ',']).next().unwrap_or("")));
        let e = text::trim(rest.split([',', ';']).next().unwrap_or("")).trim_matches(['[', ']']).to_string();
        if !e.is_empty() && !b.contains_key("editori") {
            b.insert("editori".into(), json!([e]));
        }
    }
}

pub fn sbn_brief(r: &Value) -> Book {
    let mut b = Book::new();
    let s = |k: &str| r[k].as_str().unwrap_or("");
    crate::metadata::add(&mut b, "bid", s("codiceIdentificativo"));
    sbn_title(&mut b, s("titolo"));
    person(&mut b, s("autorePrincipale"), "principale");
    sbn_publication(&mut b, s("pubblicazione"));
    b
}

pub fn sbn_full(r: &Value) -> Book {
    let mut b = sbn_brief(r);
    let s = |k: &str| r[k].as_str().unwrap_or("");
    for n in r["nomi"].as_array().into_iter().flatten().filter_map(|n| n.as_str()) {
        if let Some(m) = re!(r"^\[([^\]]+)\]\s*(.+)$").captures(n) {
            let role = match text::trim(&m[1]).to_lowercase().as_str() {
                "autore" | "coautore" => "principale",
                "curatore" | "curatrice" => "curatore",
                "traduttore" | "traduttrice" => "traduttore",
                "illustratore" | "illustratrice" => "illustratore",
                _ => continue,
            };
            // "Rossi, Mario <1950- > , altri": what follows the date is not the name
            let raw = re!(r">\s*,.*$").replace(&m[2], ">").into_owned();
            person(&mut b, &raw, role);
        }
    }
    // The current service sends names without a role; the title statement says it instead.
    let resp = text::normalize_scraped(s("titolo"));
    if let Some((_, resp)) = resp.split_once(" / ") {
        for part in resp.split(" ; ") {
            for (rx, role) in [
                (re!(r"(?i)\b(?:traduzion[ei]|tradott[oaie]|trad\.|traduttor[ei]|traduttrice)\b.*?\b(?:di|da|by)\s+(.+)$"), "traduttore"),
                (re!(r"(?i)\b(?:a\s+cura|cura)\s+di\s+(.+)$"), "curatore"),
                (re!(r"(?i)\b(?:illustrazioni|illustrat[oaie]|disegni)\b.*?\b(?:di|da)\s+(.+)$"), "illustratore"),
            ] {
                if let Some(m) = rx.captures(part) {
                    // Trust it only when SBN lists the same person among the names.
                    for n in r["nomi"].as_array().into_iter().flatten().filter_map(|n| n.as_str()) {
                        let clean = names::unquoted(n);
                        if m[1].split([',', '&']).flat_map(|x| x.split(" e ")).any(|x| names::same(x, &clean)) {
                            person(&mut b, n, role);
                        }
                    }
                }
            }
        }
    }
    put(&mut b, "edizione", text::clean_edition(&text::normalize_scraped(s("edizione"))));
    crate::metadata::add(&mut b, "physical_description", s("descrizioneFisica"));
    if let Some(p) = pages(s("descrizioneFisica")) {
        put(&mut b, "numero_pagine", p);
    }
    if !s("collezione").is_empty() {
        series(&mut b, s("collezione"));
    }
    put(&mut b, "lingua", lang::normalize(s("linguaPubblicazione")));
    dewey(&mut b, s("classificazioneDewey"));
    b
}

fn sbn(web: &dyn Fetch, i: &str) -> Result<Option<Book>, String> {
    let Some(d) = get_json(web, &format!("https://opac.sbn.it/opacmobilegw/search.json?isbn={i}&rows=1"), None)? else { return Ok(None) };
    let r = &d["briefRecords"][0];
    if r.is_null() {
        return Ok(None);
    }
    let bid = r["codiceIdentificativo"].as_str().unwrap_or("");
    match get_json(web, &format!("https://opac.sbn.it/opacmobilegw/full.json?bid={}", enc(bid)), None) {
        Ok(Some(f)) if f["titolo"].is_string() => {
            let mut book = sbn_full(&f);
            crate::metadata::add(&mut book, "bid", bid);
            Ok(Some(book))
        }
        _ => Ok(Some(sbn_brief(r))),
    }
}

// ---- Open Library ----------------------------------------------------------

fn ol_text(v: &Value) -> &str {
    v.as_str().or_else(|| v["value"].as_str()).unwrap_or("")
}

/// Title and author can identify a work even when no ISBN is known.
#[derive(Default)]
pub(crate) struct Work {
    pub description: String,
    pub unique: bool,
}

pub(crate) fn work_details(web: &dyn Fetch, title: &str, author: &str) -> Result<Work, String> {
    let mut result = Work::default();
    if title.is_empty() || author.is_empty() { return Ok(result); }
    let url = format!("https://openlibrary.org/search.json?title={}&author={}&fields=key,title,author_name&limit=5", enc(title), enc(author));
    let Some(found) = get_json(web, &url, None)? else { return Ok(result) };
    let mut ids = Vec::new();
    for row in found["docs"].as_array().into_iter().flatten().take(5) {
        let key = row["key"].as_str().unwrap_or("");
        if !re!(r"\A/works/OL[0-9]{1,12}W\z").is_match(key) || ids.contains(&key) { continue; }
        let people: Vec<_> = row["author_name"].as_array().into_iter().flatten().map(|name| json!({"titolo":row["title"],"autore":name})).collect();
        if pick(&people, title, Some(author), None, None).is_some() { ids.push(key); }
    }
    result.unique = ids.len() == 1 && found["numFound"].as_u64().unwrap_or(0) <= 5;
    for key in ids.into_iter().take(3) {
        if let Some(work) = get_json(web, &format!("https://openlibrary.org{key}.json"), None)? {
            result.description = text::html_to_plain(ol_text(&work["description"]));
            if !result.description.is_empty() { break; }
        }
    }
    Ok(result)
}

pub fn open_library(web: &dyn Fetch, i: &str) -> Result<Option<Book>, String> {
    const B: &str = "https://openlibrary.org";
    let Some(e) = get_json(web, &format!("{B}/isbn/{i}.json"), None)? else { return Ok(None) };
    let mut b = Book::new();
    put(&mut b, "titolo", ol_text(&e["title"]));
    if !b.contains_key("titolo") {
        return Ok(None);
    }
    put(&mut b, "sottotitolo", ol_text(&e["subtitle"]));
    let work = e["works"][0]["key"].as_str().filter(|k| re!(r"\A/works/OL\d+W\z").is_match(k)).and_then(|k| get_json(web, &format!("{B}{k}.json"), None).ok().flatten()).unwrap_or(Value::Null);
    if let Some(w) = e["works"][0]["key"].as_str().and_then(|k| crate::services::number("ol_opera", k.rsplit('/').next()?)) { b.insert("identificatori".into(), json!({ "ol_opera": w })); }
    use crate::metadata::{add, joined, scalar};
    scalar(&mut b,"prima_uscita",&work["first_publish_date"]);
    scalar(&mut b,"data_pubblicazione",&e["publish_date"]);
    scalar(&mut b,"lc_classification",&e["lc_classifications"][0]);
    scalar(&mut b,"oclc",&e["oclc_numbers"][0]);
    scalar(&mut b,"lccn",&e["lccn"][0]);
    scalar(&mut b,"doi",&e["identifiers"]["doi"][0]);
    scalar(&mut b,"titolo_originale",&e["translation_of"]);
    for (field,key) in [("ambientazione","subject_places"),("periodo","subject_times"),("soggetti","subjects")] {
        add(&mut b,field,&joined(&work[key],"name"));
        add(&mut b,field,&joined(&e[key],"name"));
    }
    put(&mut b,"dimensioni",ol_text(&e["physical_dimensions"]));
    add(&mut b,"indice",&e["table_of_contents"].as_array().into_iter().flatten().filter_map(|x|x["title"].as_str()).take(200).collect::<Vec<_>>().join("\n"));
    let mut people: Vec<&str> = e["authors"].as_array().into_iter().flatten().filter_map(|a| a["key"].as_str()).collect();
    if people.is_empty() {
        people = work["authors"].as_array().into_iter().flatten().filter_map(|a| a["author"]["key"].as_str()).collect();
    }
    for k in people.into_iter().filter(|k| re!(r"\A/authors/OL\d+A\z").is_match(k)).take(6) {
        if let Ok(Some(a)) = get_json(web, &format!("{B}{k}.json"), None) {
            person(&mut b, ol_text(&a["name"]), "principale");
        }
    }
    let mut extra: Vec<(String, String)> = e["contributors"].as_array().into_iter().flatten().map(|c| (ol_text(&c["name"]).into(), ol_text(&c["role"]).into())).collect();
    for c in e["contributions"].as_array().into_iter().flatten().filter_map(|c| c.as_str()) {
        if let Some(m) = re!(r"^(.+?)\s*\(([^)]+)\)\s*$").captures(c) {
            extra.push((m[1].into(), m[2].into()));
        }
    }
    for (n, r) in extra {
        let r = r.to_lowercase();
        if r.contains("narrator") || r.contains("read by") {put(&mut b,"interpreti",n.clone());}
        if r.contains("cover art") || r.contains("copertina") {add(&mut b,"copertinista",&n);}
        let role = if re!(r"\b(editor|curatore|curatrice)\b").is_match(&r) { "curatore" } else if re!(r"\b(translator|traduttore|traduttrice)\b").is_match(&r) { "traduttore" } else if re!(r"\b(illustrator|illustratore|illustratrice)\b").is_match(&r) { "illustratore" } else { continue };
        person(&mut b, &n, role);
    }
    if let Some(p) = e["publishers"][0].as_str() {
        b.insert("editori".into(), json!([text::normalize_scraped(p)]));
    }
    if let Some(y) = year(ol_text(&e["publish_date"])) {
        put(&mut b, "anno_pubblicazione", y);
    }
    if let Some(p) = e["number_of_pages"].as_i64().filter(|p| *p > 0) {
        put(&mut b, "numero_pagine", p);
    }
    put(&mut b, "edizione", text::clean_edition(ol_text(&e["edition_name"])));
    let places: Vec<String> = e["publish_places"].as_array().into_iter().flatten().map(|p| p["name"].as_str().or(p.as_str()).unwrap_or("").to_string()).collect();
    put(&mut b, "luogo_pubblicazione", text::places(&places));
    let f = ol_text(&e["physical_format"]).to_lowercase();
    let fmt = if f.contains("mass market") { "Tascabile" } else if f.contains("paperback") { "Brossura" } else if f.contains("hardcover") { "Rilegato" } else if f.contains("ebook") { "eBook" } else { ol_text(&e["physical_format"]) };
    put(&mut b, "formato", fmt);
    if matches!(fmt,"Brossura"|"Rilegato"){add(&mut b,"legatura",fmt);}
    if f.contains("audio") { put(&mut b,"tipo_media","audiolibro");add(&mut b,"formato_audio",fmt); }
    let d = if ol_text(&work["description"]).is_empty() { ol_text(&e["description"]) } else { ol_text(&work["description"]) };
    put(&mut b, "descrizione", d);
    if let Some(s) = e["series"][0].as_str() {
        series(&mut b, s);
    }
    if let Some(l) = e["languages"][0]["key"].as_str() {
        put(&mut b, "lingua", lang::normalize(l.rsplit('/').next().unwrap_or("")));
    }
    let subj: Vec<&str> = work["subjects"].as_array().into_iter().flatten().filter_map(|s| s.as_str()).filter(|s| s.len() < 40 && !s.contains([':', '='])).take(5).collect();
    put(&mut b, "parole_chiave", subj.join(", "));
    if let Some(d) = e["dewey_decimal_class"][0].as_str() {
        dewey(&mut b, d);
    }
    let cover = match e["covers"][0].as_i64().filter(|c| *c > 0) {
        Some(c) => format!("https://covers.openlibrary.org/b/id/{c}-L.jpg"),
        None => String::new(),
    };
    put(&mut b, "copertina_url", cover);
    Ok(Some(b))
}

// ---- Google Books ----------------------------------------------------------

pub fn google(web: &dyn Fetch, i: &str, key: Option<&str>) -> Result<Option<Book>, String> {
    let Some(d) = get_json(web, &format!("https://www.googleapis.com/books/v1/volumes?q=isbn:{i}"), key.map(|k| ("X-Goog-Api-Key", k)))? else { return Ok(None) };
    let v = &d["items"][0]["volumeInfo"];
    if !v["title"].is_string() {
        return Ok(None);
    }
    let mut b = Book::new();
    let s = |k: &str| v[k].as_str().unwrap_or("");
    crate::metadata::add(&mut b,"data_pubblicazione",s("publishedDate"));
    crate::metadata::add(&mut b,"soggetti",&crate::metadata::joined(&v["categories"],"name"));
    if s("maturityRating")=="MATURE"{crate::metadata::add(&mut b,"pubblico","MATURE");}
    let dims=["height","width","thickness"].iter().filter_map(|k|v["dimensions"][*k].as_str()).collect::<Vec<_>>().join(" × ");
    put(&mut b,"dimensioni",dims);
    put(&mut b, "titolo", s("title"));
    put(&mut b, "sottotitolo", s("subtitle"));
    for a in v["authors"].as_array().into_iter().flatten().filter_map(|a| a.as_str()) {
        person(&mut b, a, "principale");
    }
    if !s("publisher").is_empty() {
        b.insert("editori".into(), json!([text::normalize_scraped(s("publisher"))]));
    }
    if let Some(y) = year(s("publishedDate")) {
        put(&mut b, "anno_pubblicazione", y);
    }
    if let Some(p) = v["pageCount"].as_i64().filter(|p| *p > 0) {
        put(&mut b, "numero_pagine", p);
    }
    put(&mut b, "descrizione", s("description"));
    put(&mut b, "lingua", lang::normalize(s("language").split('-').next().unwrap_or("")));
    let cat: Vec<&str> = v["categories"].as_array().into_iter().flatten().filter_map(|c| c.as_str()).collect();
    put(&mut b, "parole_chiave", cat.join(", "));
    if let Some(u) = ["extraLarge", "large", "medium", "small", "thumbnail", "smallThumbnail"].iter().find_map(|k| v["imageLinks"][*k].as_str()) {
        put(&mut b, "copertina_url", u.replacen("http://", "https://", 1).replace("&edge=curl", ""));
    }
    Ok(Some(b))
}

// ---- national libraries over SRU -------------------------------------------

struct Marc(Vec<(String, Vec<(char, String)>)>, String);

impl Marc {
    fn all<'a>(&'a self, tag: &str) -> impl Iterator<Item = &'a Vec<(char, String)>> + use<'a> {
        let tag = tag.to_string();
        self.0.iter().filter(move |f| f.0 == tag).map(|f| &f.1)
    }
    fn one<'a>(&'a self, tag: &str, code: char) -> &'a str {
        self.all(tag).find_map(|f| sub(f, code)).unwrap_or("")
    }
}
fn sub(f: &[(char, String)], code: char) -> Option<&str> {
    f.iter().find(|x| x.0 == code).map(|x| x.1.as_str())
}

/// The MARC records of an SRU answer, whatever prefix the elements carry.
fn marcs(xml: &[u8]) -> Result<Vec<Marc>, String> {
    use quick_xml::{events::Event, Reader};
    let src = String::from_utf8_lossy(xml);
    let mut rd = Reader::from_str(&src);
    let (mut out, mut m) = (vec![], Marc(vec![], String::new()));
    let (mut code, mut buf, mut c008) = (None::<char>, String::new(), false);
    loop {
        let ev = rd.read_event().map_err(|e| e.to_string())?;
        match ev {
            Event::Eof => break,
            Event::Start(e) => {
                let attr = |n: &str| e.attributes().flatten().find(|a| a.key.as_ref() == n.as_bytes()).map(|a| String::from_utf8_lossy(&a.value).into_owned()).unwrap_or_default();
                match e.local_name().as_ref() {
                    b"datafield" => m.0.push((attr("tag"), vec![])),
                    b"subfield" => { code = attr("code").chars().next(); buf.clear() }
                    b"controlfield" => { c008 = attr("tag") == "008"; buf.clear() }
                    _ => {}
                }
            }
            Event::Text(t) => buf.push_str(&t.decode().map_err(|e| e.to_string())?),
            Event::GeneralRef(r) => {
                let n = r.decode().map_err(|e| e.to_string())?;
                buf.push_str(&text::decode_entities(&format!("&{n};")));
            }
            Event::CData(t) => buf.push_str(&String::from_utf8_lossy(&t)),
            Event::End(e) => match e.local_name().as_ref() {
                b"subfield" => if let (Some(c), Some(f)) = (code.take(), m.0.last_mut()) { f.1.push((c, text::normalize_scraped(&buf))) },
                b"controlfield" => if c008 { m.1 = buf.clone(); c008 = false },
                b"record" if !m.0.is_empty() => out.push(std::mem::replace(&mut m, Marc(vec![], String::new()))),
                _ => {}
            },
            _ => {}
        }
    }
    if !m.0.is_empty() {
        out.push(m);
    }
    Ok(out)
}

fn isbd(s: &str) -> &str {
    s.trim_end_matches([' ', '/', ':', ';', ',', '=', '.'])
}

pub fn marc21(xml: &[u8]) -> Result<Option<Book>, String> {
    Ok(marcs(xml)?.first().and_then(marc21_book))
}
fn marc21_book(m: &Marc) -> Option<Book> {
    let mut b = Book::new();
    put(&mut b, "titolo", isbd(m.one("245", 'a')));
    put(&mut b, "sottotitolo", isbd(m.one("245", 'b')));
    for tag in ["100", "700"] {
        for f in m.all(tag) {
            // $4 is the code, $e the word in the language of the catalogue
            let r = f.iter().filter(|x| x.0 == '4' || x.0 == 'e').map(|x| x.1.to_lowercase()).collect::<Vec<_>>().join(" ");
            let role = if ["trl", "transl", "tradu", "übers"].iter().any(|x| r.contains(x)) { "traduttore" } else if r.contains("ill") { "illustratore" } else if r.contains("edt") || r.contains("hrsg") || r.contains("red") || (r.contains("editor") && !r.contains("director")) || r.contains("a cura") { "curatore" } else if r.contains("clr") { "colorista" } else if r.is_empty() || r.contains("aut") || r.contains("cmp") || r.contains("compos") || tag == "100" { "principale" } else { continue };
            person(&mut b, sub(f, 'a').unwrap_or(""), role);
        }
    }
    let p = if m.all("264").next().is_some() { "264" } else { "260" };
    // "[S.l.]" in one field does not hide the place in the other
    for t in ["264", "260"] { put(&mut b, "luogo_pubblicazione", text::clean_place(m.one(t, 'a'))); }
    let e = isbd(m.one(p, 'b'));
    if !e.is_empty() {
        b.insert("editori".into(), json!([e]));
    }
    if let Some(y) = year(m.one(p, 'c')).or_else(|| year(m.1.get(7..11).unwrap_or(""))) {
        put(&mut b, "anno_pubblicazione", y);
    }
    if let Some(n) = pages(m.one("300", 'a')) {
        put(&mut b, "numero_pagine", n);
    }
    put(&mut b, "edizione", text::clean_edition(m.one("250", 'a')));
    if let Some(f) = m.all("490").next() {
        put(&mut b, "collana", isbd(sub(f, 'a').unwrap_or("")));
        put(&mut b, "numero_serie", re!(r"\d+").find(sub(f, 'v').unwrap_or("")).map(|x| x.as_str()).unwrap_or(""));
    }
    for (k,tag,code) in [("titolo_originale","240",'a'),("data_pubblicazione",p,'c'),("lc_classification","050",'a'),("lccn","010",'a'),("indice","505",'a'),("illustrazioni","300",'b'),("pubblico","521",'a'),("soggetti","650",'a'),("ambientazione","651",'a'),("periodo","648",'a'),("canali","344",'g'),("velocita","344",'c'),("formato_audio","347",'b'),("formato_video","346",'a'),("proporzioni","345",'c'),("studio_audio","518",'p')] {
        crate::metadata::add(&mut b,k,isbd(m.one(tag,code)));
    }
    for f in m.all("024"){
        if sub(f,'2')==Some("doi"){crate::metadata::add(&mut b,"doi",sub(f,'a').unwrap_or(""));}
    }
    put(&mut b,"dimensioni",isbd(m.one("300",'c')));
    let physical=m.one("300",'a').to_lowercase();
    if physical.contains("audio") || m.one("336",'b')=="spw" {
        put(&mut b,"interpreti",isbd(m.one("511",'a')));
        crate::metadata::add(&mut b,"physical_description",m.one("300",'a'));
        if m.one("336",'b')=="spw"{put(&mut b,"tipo_media","audiolibro");}
    }
    put(&mut b, "descrizione", m.one("520", 'a'));
    dewey(&mut b, m.one("082", 'a'));
    put(&mut b, "lingua", lang::normalize(m.1.get(35..38).unwrap_or(m.one("041", 'a')).trim_matches(['|', ' '])));
    put(&mut b, "original_languages", lang::normalize(m.one("041", 'h')));
    b.contains_key("titolo").then_some(b)
}

pub fn unimarc(xml: &[u8]) -> Result<Option<Book>, String> {
    Ok(marcs(xml)?.first().and_then(unimarc_book))
}
fn unimarc_book(m: &Marc) -> Option<Book> {
    let mut b = Book::new();
    put(&mut b, "titolo", isbd(m.one("200", 'a')));
    put(&mut b, "sottotitolo", isbd(m.one("200", 'e')));
    for tag in ["700", "701", "702"] {
        for f in m.all(tag) {
            let role = match sub(f, '4').unwrap_or(if tag == "702" { "" } else { "070" }).trim_start_matches(|c: char| !c.is_ascii_digit()) {
                "070" | "230" => "principale",
                "730" => "traduttore",
                "440" => "illustratore",
                "340" | "651" => "curatore",
                "410" => "colorista",
                _ => continue,
            };
            person(&mut b, &format!("{} {}", sub(f, 'b').unwrap_or(""), sub(f, 'a').unwrap_or("")), role);
        }
    }
    let p = if m.all("214").next().is_some() { "214" } else { "210" };
    for t in ["214", "210"] { put(&mut b, "luogo_pubblicazione", text::clean_place(m.one(t, 'a'))); }
    if !m.one(p, 'c').is_empty() {
        b.insert("editori".into(), json!([isbd(m.one(p, 'c'))]));
    }
    if let Some(y) = year(m.one(p, 'd')) {
        put(&mut b, "anno_pubblicazione", y);
    }
    if let Some(n) = pages(m.one("215", 'a')) {
        put(&mut b, "numero_pagine", n);
    }
    put(&mut b, "edizione", text::clean_edition(m.one("205", 'a')));
    for tag in ["225", "410"] {
        put(&mut b, "collana", isbd(sub_any(m, tag, &['a', 't'])));
        put(&mut b, "numero_serie", sub_any(m, tag, &['v']));
    }
    for (k,tag,code) in [("titolo_originale","500",'a'),("data_pubblicazione",p,'d'),("illustrazioni","215",'c'),("indice","327",'a'),("soggetti","606",'a'),("doi","017",'a')] {
        if tag!="017" || m.one("017",'2')=="doi" {crate::metadata::add(&mut b,k,isbd(m.one(tag,code)));}
    }
    put(&mut b,"dimensioni",isbd(m.one("215",'d')));
    put(&mut b, "descrizione", m.one("330", 'a'));
    dewey(&mut b, m.one("676", 'a'));
    put(&mut b, "lingua", lang::normalize(m.one("101", 'a')));
    put(&mut b, "original_languages", lang::normalize(m.one("101", 'c')));
    b.contains_key("titolo").then_some(b)
}
fn sub_any<'a>(m: &'a Marc, tag: &str, codes: &[char]) -> &'a str {
    codes.iter().map(|c| m.one(tag, *c)).find(|s| !s.is_empty()).unwrap_or("")
}

/// A library that answers SRU queries, with the words it uses for an ISBN and for any word.
struct Sru {
    name: &'static str,
    url: &'static str,
    schema: &'static str,
    isbn: fn(&str) -> String,
    any: fn(&str) -> String,
    unimarc: bool,
}
const SRU: [Sru; 6] = [
    // books printed before 2007 are only listed under their ISBN-10
    Sru { name: "BnF", url: "https://catalogue.bnf.fr/api/SRU?version=1.2", schema: "unimarcXchange", isbn: |i| format!("bib.isbn any \"{}{i}\"", isbn::to10(i).map(|t| t + " ").unwrap_or_default()), any: |q| format!("bib.anywhere all \"{q}\""), unimarc: true },
    Sru { name: "DNB", url: "https://services.dnb.de/sru/dnb?version=1.1", schema: "MARC21-xml", isbn: |i| format!("num={i}"), any: |q| format!("woe all \"{q}\""), unimarc: false },
    Sru { name: "Libris", url: "https://libris.kb.se/sru/libris?version=1.1", schema: "marcxml", isbn: |i| format!("isbn={i}"), any: |q| q.split(' ').map(|w| format!("\"{w}\"")).collect::<Vec<_>>().join(" and "), unimarc: false },
    Sru { name: "Library of Congress", url: "http://lx2.loc.gov:210/LCDB?version=1.1", schema: "marcxml", isbn: |i| format!("bath.isbn={i}"), any: |q| format!("cql.serverChoice all \"{q}\""), unimarc: false },
    Sru { name: "BIBSYS", url: "https://bibsys.alma.exlibrisgroup.com/view/sru/47BIBSYS_NETWORK?version=1.2", schema: "marcxml", isbn: |i| format!("alma.isbn={i}"), any: |q| format!("alma.all_for_ui all \"{q}\""), unimarc: false },
    Sru { name: "K10plus", url: "http://sru.k10plus.de/opac-de-627?version=1.1", schema: "marcxml", isbn: |i| format!("pica.isb={i}"), any: |q| format!("pica.all=\"{q}\""), unimarc: false },
];

impl Sru {
    fn ask(&self, web: &dyn Fetch, query: &str, max: u8) -> Result<Vec<(Book, Option<String>)>, String> {
        let p = web.get(&format!("{}&operation=searchRetrieve&query={}&recordSchema={}&maximumRecords={max}", self.url, enc(query), self.schema), None)?;
        if p.status != 200 {
            return Err(format!("HTTP {}", p.status));
        }
        Ok(marcs(&p.bytes)?.iter().filter_map(|m| {
            let i = m.all(if self.unimarc { "010" } else { "020" }).filter_map(|f| sub(f, 'a')).find_map(|v| isbn::typed(v.split(' ').next().unwrap_or("")));
            (if self.unimarc { unimarc_book(m) } else { marc21_book(m) }).map(|b| (b, i))
        }).collect())
    }
}


// ---- putting it together ---------------------------------------------------

// ---- a source of one's own --------------------------------------------------

/// Keys a person can set: Google Books, and a JSON service of their own.
#[derive(Default)]
pub struct Keys {
    pub discogs: Option<String>,
    pub bgg: Option<String>,
    /// Language of the interface: films have a title in each.
    pub lingua: String,
    /// Languages of the edition that is asked about, as its record names them ("Italiano, English"): empty when there is no record yet.
    pub edizione: String,
    pub google: Option<String>,
    pub tmdb: Option<String>,
    pub omdb: Option<String>,
    pub comicvine: Option<String>,
    pub europeana: Option<String>,
    /// The catalogues added by the extensions.
    pub added: Vec<crate::extensions::Source>,
    pub custom_url: Option<String>,
    pub custom_key: Option<String>,
    /// Seconds the server is waited for.
    pub custom_timeout: Option<u64>,
}

pub fn custom_url_ok(u: &str) -> bool {
    url::Url::parse(&u.replace("{isbn}", "9780000000000")).is_ok_and(|u| u.scheme() == "https" && allowed(&u).is_ok())
}

fn custom_page(web: &dyn Fetch, k: &Keys, code: &str) -> Result<Page, String> {
    let endpoint = k.custom_url.as_deref().unwrap_or("");
    if !custom_url_ok(endpoint) {
        return Err("https only".into());
    }
    let e = endpoint.trim_end_matches('/');
    let url = if e.contains("{isbn}") { e.replace("{isbn}", code) } else { format!("{e}{}isbn={code}", if e.contains('?') { "&" } else { "?" }) };
    web.get_within(&url, Some(("X-API-Key", k.custom_key.as_deref().unwrap_or(""))), k.custom_timeout.unwrap_or(10).clamp(5, 60))
}

/// The JSON contract of Pinakes' "API Book Scraper" plugin, English or Italian names.
pub(crate) fn custom(web: &dyn Fetch, k: &Keys, code: &str) -> Result<Option<Book>, String> {
    let p = custom_page(web, k, code)?;
    match p.status {
        200 => Ok(custom_book(&serde_json::from_slice(&p.bytes).map_err(|e| e.to_string())?, k.custom_url.as_deref().unwrap_or(""))),
        404 => Ok(None),
        s => Err(format!("HTTP {s}")),
    }
}

/// How the server answers for a code, and which of the things one wants from it came.
pub fn custom_state(web: &dyn Fetch, k: &Keys, code: &str) -> Value {
    if k.custom_url.is_none() {
        return json!({ "stato": "assente" });
    }
    let (state, b) = match custom_page(web, k, code) {
        Ok(p) if [401, 403].contains(&p.status) => ("rifiutato", None),
        Ok(p) if [200, 404].contains(&p.status) => match serde_json::from_slice::<Value>(&p.bytes) {
            Ok(v) if p.status == 200 => custom_book(&v, k.custom_url.as_deref().unwrap_or("")).map_or(("sconosciuto", None), |b| ("ok", Some(b))),
            Ok(_) => ("sconosciuto", None),
            // a web page is no answer: the address is wrong
            Err(_) => ("strano", None),
        },
        _ => ("muto", None),
    };
    let has = |f: &str| b.as_ref().is_some_and(|b| b.contains_key(f));
    json!({ "stato": state, "codice": code, "titolo": has("titolo"), "descrizione": has("descrizione"), "copertina": has("copertina_url") })
}

/// A picture of one's own server goes first, if it is really there: if not it comes back, to be the last.
pub(crate) fn own_cover_first(web: &dyn Fetch, covers: &mut Vec<Value>, own: Option<Value>) -> Option<Value> {
    let u = own?;
    if cover(web, u.as_str()?).is_err() {
        return Some(u);
    }
    covers.insert(0, u);
    None
}

pub(crate) fn custom_book(d: &Value, endpoint: &str) -> Option<Book> {
    if !d["error"].is_null() || d["success"] == false {
        return None;
    }
    let d = if d["data"].is_object() { &d["data"] } else { d };
    let one = |k: &[&str]| k.iter().map(|k| &d[*k]).find(|v| !v.is_null()).cloned().unwrap_or(Value::Null);
    let txt = |k: &[&str]| match one(k) { Value::String(s) => s, Value::Number(n) => n.to_string(), _ => String::new() };
    let list = |k: &[&str]| -> Vec<String> {
        match one(k) {
            Value::String(s) => vec![s],
            Value::Array(a) => a.iter().filter_map(|x| x.as_str().or(x["name"].as_str()).or(x["nome"].as_str()).map(String::from)).collect(),
            _ => vec![],
        }
    };
    let mut b = Book::new();
    for (k, from) in [
        ("titolo", &["title", "titolo"][..]), ("sottotitolo", &["subtitle", "sottotitolo"]), ("descrizione", &["description", "descrizione"]),
        ("formato", &["format", "formato"]), ("dimensioni", &["dimensions", "dimensioni"]),
    ] {
        put(&mut b, k, txt(from));
    }
    crate::metadata::custom(&mut b,d);
    put(&mut b,"interpreti",txt(&["narrator","narratore","interpreti"]));
    // the picture may be given as a path of the server itself
    if let Some(u) = Some(txt(&["cover_url", "copertina_url", "image"])).filter(|u| !text::trim(u).is_empty()).and_then(|u| url::Url::parse(&endpoint.replace("{isbn}", "0")).ok()?.join(text::trim(&u)).ok()) {
        put(&mut b, "copertina_url", u.to_string());
    }
    for (k, role) in [(&["authors", "author", "autori", "autore"][..], "principale"), (&["editor", "editors", "curatore", "curatori"], "curatore"), (&["translator", "traduttore"], "traduttore"), (&["illustrator", "illustratore"], "illustratore")] {
        for n in list(k) {
            person(&mut b, &n, role);
        }
    }
    let e = text::normalize_scraped(&txt(&["publisher", "editore"]));
    if !e.is_empty() {
        b.insert("editori".into(), json!([e]));
    }
    if let Some(y) = year(&txt(&["year", "anno_pubblicazione", "anno", "publish_date", "data_pubblicazione"])) {
        put(&mut b, "anno_pubblicazione", y);
    }
    let p = txt(&["pages", "numero_pagine"]);
    if let Some(p) = p.trim().parse::<i64>().ok().filter(|p| *p > 0).or_else(|| pages(&p)) {
        put(&mut b, "numero_pagine", p);
    }
    put(&mut b, "lingua", lang::normalize(&txt(&["language", "lingua"])));
    put(&mut b, "edizione", text::clean_edition(&txt(&["edition", "edizione"])));
    put(&mut b, "luogo_pubblicazione", text::clean_place(&txt(&["place", "luogo_pubblicazione", "luogo"])));
    let mut words: Vec<String> = vec![];
    for w in list(&["subjects", "argomenti"]).into_iter().chain(list(&["genres", "generi"])).map(|w| text::collapse(&w)) {
        if !w.is_empty() && !words.iter().any(|x| text::fold(x) == text::fold(&w)) {
            words.push(w);
        }
    }
    put(&mut b, "parole_chiave", words.join(", "));
    series(&mut b, &txt(&["series", "collana"]));
    if b.contains_key("collana") {
        put(&mut b, "numero_serie", txt(&["series_number", "numero_serie"]));
    }
    if let Some(m) = crate::media::normalize(&txt(&["tipo_media", "media_type"])) {
        put(&mut b, "tipo_media", m);
    }
    if let Ok(Some(p)) = crate::catalog::price(&txt(&["price", "prezzo"])) {
        put(&mut b, "prezzo", p);
    }
    (!b.is_empty()).then_some(b)
}

/// Catalogues that know an ISBN, best first: the country's own library leads.
pub fn sources(i13: &str) -> Vec<&'static str> {
    let national = if i13.starts_with("97888") || i13.starts_with("97912") { Some("SBN") }
        else if i13.starts_with("9782") || i13.starts_with("97910") { Some("BnF") }
        else if i13.starts_with("9783") { Some("DNB") }
        else if i13.starts_with("97891") { Some("Libris") }
        else { None };
    let mut v: Vec<&str> = national.into_iter().collect();
    v.extend(["Google Books", "Open Library"]);
    if national.is_none() {
        v.push("SBN"); // Italian libraries hold a great many foreign editions
    }
    v
}

pub(crate) const CUSTOM: &str = "Fonte personale";
const EUROPEANA: &str = "Europeana";

/// The language a national library writes its subjects in.
fn house(name: &str) -> Option<&'static str> {
    match name { "SBN" => Some("it"), "BnF" => Some("fr"), "DNB" | "K10plus" => Some("de"), "Library of Congress" => Some("en"), _ => None }
}

/// Every catalogue of books, by name: the weekly check asks each one.
pub fn catalogues() -> Vec<&'static str> { ["SBN", "Open Library"].into_iter().chain(SRU.iter().map(|c| c.name)).collect() }

pub fn ask(web: &dyn Fetch, name: &str, i13: &str, k: &Keys) -> Result<Option<Book>, String> {
    if let Some(s) = k.added.iter().find(|s| s.name == name) { return s.ask(web, i13); }
    match name {
        "SBN" => sbn(web, i13),
        "Open Library" => open_library(web, i13),
        "Google Books" => google(web, i13, k.google.as_deref()),
        CUSTOM => custom(web, k, i13),
        EUROPEANA => k.europeana.as_deref().map_or(Ok(None), |key| crate::europeana::by_isbn(web, i13, key)),
        n => {
            let c = SRU.iter().find(|c| c.name == n).ok_or("unknown catalogue")?;
            Ok(c.ask(web, &(c.isbn)(i13), 1)?.into_iter().next().map(|x| x.0))
        }
    }
}

/// Looks a book up everywhere at once. The first source to know a field wins; people are taken
/// from one source only for each role, or the same author would appear under two spellings.
/// Description and subjects are taken from who wrote them in the language of the edition, when somebody did.
pub fn by_isbn(web: &dyn Fetch, input: &str, keys: &Keys) -> Res<Value> {
    let i = isbn::typed(input).ok_or_else(|| Error::new(422, "Formato ISBN non valido."))?;
    let (ten, thirteen) = isbn::variants(&i);
    let i13 = thirteen.clone().unwrap_or(i);
    let mut names: Vec<&str> = sources(&i13);
    // without a key Google answers "too many requests" to everybody
    names.retain(|n| *n != "Google Books" || keys.google.is_some());
    if keys.custom_url.is_some() {
        names.insert(0, CUSTOM);
    }
    names.extend(keys.added.iter().map(|s| s.name.as_str()));
    fn round<'a>(web: &dyn Fetch, names: &[&'a str], i13: &str, keys: &Keys) -> Vec<(&'a str, Result<Option<Book>, String>)> {
        std::thread::scope(|s| {
            let h: Vec<_> = names.iter().map(|n| (*n, s.spawn({ move || {
                let r = ask(web, n, i13, keys);
                if matches!(&r, Ok(Some(b)) if ["titolo", "autori", "editori", "anno_pubblicazione"].iter().all(|k| b.contains_key(*k))) { web.enough(); }
                r
            } }))).collect();
            let r = h.into_iter().map(|(n, t)| (n, t.join().unwrap_or_else(|_| Err("internal".into())))).collect();
            web.afresh();
            r
        })
    }
    let mut found = round(web, &names, &i13, keys);
    // nobody knows it, or only one's own server without a title: the other great libraries are asked too, at the price of some more seconds
    let titled = |found: &[(&str, Result<Option<Book>, String>)]| found.iter().any(|(_, r)| matches!(r, Ok(Some(b)) if b.contains_key("titolo")));
    if !titled(&found) {
        let rest: Vec<&str> = std::iter::once("SBN").chain(SRU.iter().map(|c| c.name)).filter(|n| !names.contains(n)).collect();
        found.extend(round(web, &rest, &i13, keys));
        names.extend(rest);
    }
    if keys.europeana.is_some() && !titled(&found) {
        found.extend(round(web, &[EUROPEANA], &i13, keys));
        names.push(EUROPEANA);
    }
    let failed: Vec<Value> = found.iter().filter_map(|(n, r)| r.as_ref().err().map(|e| json!({ "nome": n, "errore": e }))).collect();
    let (mut out, mut used, mut covers, mut own) = (Book::new(), vec![], vec![], None);
    let mut description_source=None;
    // what each catalogue wrote in words: which one is kept is known when the language of the edition is
    let mut written: Vec<(&str, &str, String)> = vec![];
    for (n, r) in found {
        let Ok(Some(mut b)) = r else { continue };
        if b.contains_key("descrizione") && description_source.is_none() { description_source=Some(n); }
        used.push(n);
        for k in ["descrizione", "parole_chiave"] {
            if let Some(t) = b.get(k).and_then(Value::as_str) { written.push((k, n, t.into())); }
        }
        if let Some(t) = b.get("extra").and_then(|e| e["soggetti"].as_str()) { written.push(("soggetti", n, t.into())); }
        // a year and a date are of one printing: beside the year of another one the date is left out, and a date that comes alone brings its year
        if let Some(d) = b.get("extra").and_then(|e| e["data_pubblicazione"].as_str()).and_then(year) {
            match out.get("anno_pubblicazione").or(b.get("anno_pubblicazione")) {
                None => { b.insert("anno_pubblicazione".into(), json!(d)); }
                Some(y) if !same_year(y, &b["extra"]["data_pubblicazione"]) => { b["extra"].as_object_mut().unwrap().shift_remove("data_pubblicazione"); }
                Some(_) => {}
            }
        }
        // the number is a place in one series: it comes with the name, or from who names the same series
        let numbered = out.get("collana").is_none_or(|c| b.get("collana").is_some_and(|mine| same_series(c, mine)));
        for (k, v) in b {
            if k == "copertina_url" {
                // Open Library covers are larger than Google's thumbnails
                if n == CUSTOM { own = Some(v) } else if n == "Open Library" { covers.insert(0, v) } else { covers.push(v) }
            } else if k == "extra" {
                crate::metadata::merge(&mut out,&v);
            } else if k == "autori" {
                let have = out.entry("autori").or_insert(json!([])).as_array_mut().unwrap();
                let roles: Vec<Value> = have.iter().map(|a| a["ruolo"].clone()).collect();
                let new: Vec<Value> = v.as_array().unwrap().iter().filter(|a| !roles.contains(&a["ruolo"])).cloned().collect();
                have.extend(new);
            } else if k != "numero_serie" || numbered {
                out.entry(k).or_insert(v);
            }
        }
    }
    // an Italian edition told in English reads as two books: the words in the language of the edition, or else of who reads, come before
    // those of the first that answered. A text that does not say its language stays where it was, and so does everything when none is wanted
    let wanted: Vec<String> = lang::codes(&keys.edizione).into_iter().chain(lang::codes(out.get("lingua").and_then(Value::as_str).unwrap_or(""))).chain([keys.lingua.clone()]).collect();
    let told = |n: &str| written.iter().find(|w| w.0 == "descrizione" && w.1 == n).and_then(|w| lang::guess(&w.2));
    for key in ["descrizione", "parole_chiave", "soggetti"] {
        // subjects are a few nouns: where they say nothing the library that wrote them does, or the description beside them
        let tongue = |w: &(&str, &str, String)| lang::guess(&w.2).or_else(|| if key == "descrizione" { None } else { house(w.1).or_else(|| told(w.1)) });
        let Some(w) = wanted.iter().find_map(|l| written.iter().filter(|w| w.0 == key).find(|w| tongue(w) == Some(l.as_str()))) else { continue };
        match key {
            "soggetti" => out["extra"]["soggetti"] = json!(w.2),
            _ => { out.insert(key.into(), json!(w.2)); }
        }
        if key == "descrizione" { description_source = Some(w.1); }
    }
    if used.is_empty() {
        let (st, msg) = if failed.len() == names.len() { (502, "I cataloghi non rispondono: controlla la connessione e riprova.") } else { (404, "Nessun catalogo conosce questo ISBN. Puoi inserire i dati a mano.") };
        return Err(Error::new(st, msg).with(json!({ "isbn10": ten, "isbn13": thirteen, "fonti": names, "errori": failed })));
    }
    out.insert("isbn10".into(), json!(ten));
    out.insert("isbn13".into(), json!(thirteen));
    let late = own_cover_first(web, &mut covers, own);
    if covers.is_empty() {
        covers.extend(goodreads_cover(web, &i13).or_else(|| shop_cover(web, ten.as_deref()?)).map(Value::from));
    }
    covers.extend(late);
    if let Some(c) = covers.first() {
        out.insert("copertina_url".into(), c.clone());
    }
    let mut value=json!({ "libro": out, "fonti": used, "copertine": covers, "errori": failed });
    if let Some(source)=description_source { value["fonte_descrizione"]=json!(source); }
    Ok(value)
}

/// Last resort for a cover: the picture the book's Goodreads page declares.
pub fn goodreads_cover(web: &dyn Fetch, i: &str) -> Option<String> {
    let p = web.get(&format!("https://www.goodreads.com/book/isbn/{i}"), None).ok().filter(|p| p.status == 200)?;
    let html = String::from_utf8_lossy(&p.bytes).into_owned();
    let tag = re!(r#"<meta[^>]+property=["']og:image["'][^>]*>"#).find(&html)?.as_str();
    let u = text::decode_entities(&re!(r#"content=["']([^"']+)["']"#).captures(tag)?[1]);
    let host = url::Url::parse(&u).ok()?.host_str()?.to_string();
    let ok = ["gr-assets.com", "media-amazon.com"].iter().any(|h| host == *h || host.ends_with(&format!(".{h}")));
    (ok && u.starts_with("https://") && !u.contains("nophoto")).then_some(u)
}

/// What Google says of a key: "ok", "rifiutato", or "muto" when nobody can tell now.
pub fn google_state(web: &dyn Fetch, key: &str) -> &'static str {
    match web.get("https://www.googleapis.com/books/v1/volumes?q=isbn:9788807900389&maxResults=1", Some(("X-Goog-Api-Key", key))) {
        Ok(p) if p.status == 200 => "ok",
        Ok(p) if [400, 401, 403].contains(&p.status) => "rifiutato",
        _ => "muto",
    }
}

/// The shop files its pictures under the ISBN-10. It has the new Italian books, which the catalogues
/// know without a picture. Its "no picture" is a tiny one, so the picture is looked at before it is offered.
fn shop_cover(web: &dyn Fetch, ten: &str) -> Option<String> {
    let u = format!("https://images-eu.ssl-images-amazon.com/images/P/{ten}.01.LZZZZZZZ.jpg");
    cover(web, &u).is_ok().then_some(u)
}

/// Title or author search, to find the ISBN of a book without a barcode at hand.
/// Editions whose title or author carry these words. The libraries of the interface language are
/// asked with the general ones; all of them when those have nothing.
pub fn by_text(web: &dyn Fetch, q: &str, keys: &Keys) -> Res<Value> {
    let q = text::collapse(&q.replace(['"', '\\', '*', '?', '<', '>', '=', '(', ')'], " "));
    if q.chars().count() < 3 {
        return Err(Error::new(422, "Scrivi almeno tre lettere."));
    }
    type Found = Result<Vec<Value>, String>;
    let item = |i: Option<String>, b: &Book, from: &str| i.map(|i| json!({ "isbn": i, "titolo": b.get("titolo"), "autore": b.get("autori").map(|a| a[0]["nome"].clone()), "editore": b.get("editori").map(|e| e[0].clone()), "anno": b.get("anno_pubblicazione"), "fonte": from }));
    let sbn = || -> Found {
        let d = get_json(web, &format!("https://opac.sbn.it/opacmobilegw/search.json?any={}&rows=12", enc(&q)), None)?.unwrap_or_default();
        Ok(d["briefRecords"].as_array().into_iter().flatten().filter_map(|r| item(isbn::typed(r["isbn"].as_str().unwrap_or("")), &sbn_brief(r), "SBN")).collect())
    };
    let ol = || -> Found {
        let d = get_json(web, &format!("https://openlibrary.org/search.json?q={}&limit=12&fields=title,subtitle,author_name,publisher,first_publish_year,isbn,cover_i", enc(&q)), None)?.unwrap_or_default();
        Ok(d["docs"].as_array().into_iter().flatten().filter_map(|d| {
            let i = d["isbn"].as_array().into_iter().flatten().filter_map(|i| i.as_str()).find_map(|i| isbn::typed(i).filter(|x| x.len() == 13))?;
            Some(json!({ "isbn": i, "titolo": d["title"], "autore": d["author_name"][0], "editore": d["publisher"][0], "anno": d["first_publish_year"], "fonte": "Open Library" }))
        }).collect())
    };
    let google = || -> Found {
        let Some(k) = &keys.google else { return Ok(vec![]) };
        let d = get_json(web, &format!("https://www.googleapis.com/books/v1/volumes?q={}&maxResults=12", enc(&q)), Some(("X-Goog-Api-Key", k)))?.unwrap_or_default();
        Ok(d["items"].as_array().into_iter().flatten().filter_map(|x| {
            let v = &x["volumeInfo"];
            let i = v["industryIdentifiers"].as_array().into_iter().flatten().filter_map(|i| i["identifier"].as_str()).filter_map(isbn::typed).max_by_key(|i| i.len())?;
            Some(json!({ "isbn": i, "titolo": v["title"], "autore": v["authors"][0], "editore": v["publisher"], "anno": year(v["publishedDate"].as_str().unwrap_or("")), "fonte": "Google Books" }))
        }).collect())
    };
    let library = |c: &Sru| -> Found { Ok(c.ask(web, &(c.any)(&q), 10)?.into_iter().filter_map(|(b, i)| item(i, &b, c.name)).collect()) };
    let own: Vec<&Sru> = SRU.iter().filter(|c| matches!((keys.lingua.as_str(), c.name), ("fr", "BnF") | ("de", "DNB"))).collect();
    let mut all: Vec<Found> = std::thread::scope(|s| {
        let (g, o) = (s.spawn(google), s.spawn(ol));
        let l: Vec<_> = own.iter().map(|c| s.spawn(|| library(c))).collect();
        let first = sbn();
        let mut v: Vec<Found> = l.into_iter().map(|t| t.join().unwrap_or_else(|_| Err("internal".into()))).collect();
        v.push(g.join().unwrap_or_else(|_| Err("internal".into())));
        if own.is_empty() { v.insert(0, first) } else { v.push(first) }
        v.push(o.join().unwrap_or_else(|_| Err("internal".into())));
        v
    });
    if !all.iter().flatten().any(|v| !v.is_empty()) {
        all.extend(std::thread::scope(|s| {
            let l: Vec<_> = SRU.iter().filter(|c| !own.iter().any(|o| o.name == c.name)).map(|c| s.spawn(|| library(c))).collect();
            l.into_iter().map(|t| t.join().unwrap_or_else(|_| Err("internal".into()))).collect::<Vec<Found>>()
        }));
    }
    if let Some(k) = keys.europeana.as_deref().filter(|_| !all.iter().flatten().any(|v| !v.is_empty())) { all.push(crate::europeana::search(web, &q, k)); }
    // Google without a key is not asked: its empty answer proves nothing
    if all.iter().filter(|r| r.is_err()).count() + usize::from(keys.google.is_none()) >= all.len() {
        return Err(Error::new(502, "I cataloghi non rispondono: controlla la connessione e riprova."));
    }
    let mut out: Vec<Value> = vec![];
    for x in all.into_iter().flatten().flatten() {
        // two without an ISBN are two books
        let same = |a: &Value, b: &Value| a["isbn"].is_string() && isbn::variants(a["isbn"].as_str().unwrap_or("")) == isbn::variants(b["isbn"].as_str().unwrap_or(""));
        if !out.iter().any(|o| same(o, &x)) {
            out.push(x);
        }
    }
    Ok(json!({ "items": out }))
}

/// Picks the result that is the item described: same title, same surname. The flag says whether
/// publisher or year confirm the edition, or it is the only one.
pub fn pick<'a>(items: &'a [Value], title: &str, who: Option<&str>, publisher: Option<&str>, year: Option<i64>) -> Option<(&'a Value, bool)> {
    let head = |s: &str| text::fold(&text::collapse(s.split([':', '/']).next().unwrap_or(""))).trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    let words = |s: &str| -> Vec<String> { text::fold(s).split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 1).map(String::from).collect() };
    let want = head(title);
    let near = |a: &Value, b: &str| { let (a, b) = (words(a.as_str().unwrap_or("")), words(b)); !b.is_empty() && b.iter().filter(|w| a.contains(w)).count() * 2 >= b.len() };
    // "Primo Levi" and "Levi, Primo": every word of the shorter name must be there
    let person = |a: &str, b: &str| { let (a, b) = (words(a), words(b)); !a.is_empty() && !b.is_empty() && (a.iter().all(|w| b.contains(w)) || b.iter().all(|w| a.contains(w))) };
    let same: Vec<&Value> = items.iter().filter(|x| !want.is_empty() && head(x["titolo"].as_str().unwrap_or("")) == want && who.is_none_or(|w| person(x["autore"].as_str().unwrap_or(""), w))).collect();
    let first = same.first()?;
    // a title alone is enough only when every result is by the same person
    if who.is_none() && !same.iter().all(|x| person(x["autore"].as_str().unwrap_or(""), first["autore"].as_str().unwrap_or(""))) {
        return None;
    }
    let score = |x: &Value| usize::from(publisher.is_some_and(|p| near(&x["editore"], p))) + usize::from(year.is_some() && x["anno"].as_i64() == year);
    let best = same.iter().copied().rev().max_by_key(|x| score(x))?;
    Some((best, score(best) > 0 || same.len() == 1))
}

/// What a machine answers: a page, or another address to go to.
pub enum Step { Page(Page), On(String) }

/// The mark of an address that may be asked only of some machines: `#solo=a.org,b.org` at its end. It is never sent, and goes with
/// the address wherever it is kept until the moment it is asked.
pub const ALONE: &str = "solo=";
/// Goes from the address to its page, and looks at each address on the way before anything is asked of it.
pub fn walk(target: &str, key: Key, step: &mut dyn FnMut(&url::Url, usize) -> Result<Step, String>) -> Result<Page, String> {
    let mut u = url::Url::parse(target).map_err(|e| e.to_string())?;
    let origin = u.host_str().map(String::from);
    let only: Option<Vec<String>> = u.fragment().and_then(|f| f.strip_prefix(ALONE)).map(|l| l.split(',').map(String::from).collect());
    for turn in 0..5 {
        u.set_fragment(None);
        allowed(&u)?;
        if only.as_ref().is_some_and(|l| u.scheme() != "https" || !l.iter().any(|h| u.host_str() == Some(h))) { return Err("redirect not allowed".into()); }
        // a key never follows a redirect to another host
        if key.is_some() && (u.host_str().map(String::from) != origin || u.scheme() != "https") { return Err("redirect not allowed".into()); }
        match step(&u, turn)? {
            Step::Page(p) => return Ok(p),
            Step::On(l) => u = u.join(&l).map_err(|e| e.to_string())?,
        }
    }
    Err("too many redirects".into())
}

/// The extension when the bytes really are a picture this app can show.
pub fn image_kind(b: &[u8]) -> Option<(&'static str, &'static str)> {
    if b.starts_with(&[0xff, 0xd8, 0xff]) { Some(("jpg", "image/jpeg")) }
    else if b.starts_with(b"\x89PNG\r\n\x1a\n") { Some(("png", "image/png")) }
    else if b.starts_with(b"GIF8") { Some(("gif", "image/gif")) }
    else if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" { Some(("webp", "image/webp")) }
    else { None }
}

pub fn cover(web: &dyn Fetch, url: &str) -> Res<Vec<u8>> {
    let p = web.get(url, None).map_err(|e| if e == "too large" { Error::new(413, "L'immagine supera i 10 MB.") } else { Error::new(502, "Copertina non scaricata.").with(json!({ "detail": e })) })?;
    // Open Library answers "no cover" with a 43-byte picture
    if p.status != 200 || p.bytes.len() < 500 || image_kind(&p.bytes).is_none() {
        return Err(Error::new(422, "L'indirizzo non contiene un'immagine utilizzabile."));
    }
    Ok(p.bytes)
}
