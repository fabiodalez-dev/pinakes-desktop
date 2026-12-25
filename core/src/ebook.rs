//! What a digital book says of itself: which kind of file it is, who wrote it, its cover, whether it is locked.
//! The files come from anywhere: every part is read up to a limit, and nothing is ever unpacked on the disk.
use crate::{isbn, markup::{self, El}, text, Error, Res};
use serde_json::{json, Map, Value};
use std::{fs::File, io::{BufReader, Read, Seek, SeekFrom}, path::Path};

/// Ending and kind for the browser. What is heard comes after what is read.
pub const FORMATS: [(&str, &str); 14] = [("epub", "application/epub+zip"), ("pdf", "application/pdf"), ("mobi", "application/x-mobipocket-ebook"), ("azw3", "application/vnd.amazon.ebook"), ("cbz", "application/vnd.comicbook+zip"), ("cbr", "application/vnd.comicbook-rar"), ("fb2", "application/x-fictionbook+xml"),
    ("mp3", "audio/mpeg"), ("m4b", "audio/mp4"), ("m4a", "audio/mp4"), ("ogg", "audio/ogg"), ("flac", "audio/flac"), ("wav", "audio/wav"), ("aac", "audio/aac")];
pub fn mime(kind: &str) -> &'static str { FORMATS.iter().find(|f| f.0 == kind).map_or("application/octet-stream", |f| f.1) }
pub fn heard(kind: &str) -> bool { FORMATS.iter().skip(7).any(|f| f.0 == kind) }

/// A page, a style, a list of contents: words, never more than this.
pub const WORDS: u64 = 20 << 20;
/// One picture inside a book.
pub const PICTURE: u64 = 40 << 20;
const ENTRIES: usize = 50_000;
/// The chapters of a book.
const CHAPTERS: usize = 5000;
/// What has to be read all at once to be understood.
pub const WHOLE: u64 = 400 << 20;

fn odd() -> Error { Error::new(422, "Il file è illeggibile o danneggiato.") }
fn lost() -> Error { Error::new(404, "Elemento non trovato.") }

/// What a file is, by what it holds; its ending only tells apart what inside is the same.
pub fn kind(path: &Path, name: &str) -> Res<&'static str> {
    let no = || Error::new(422, "Formato non riconosciuto. Formati ammessi: EPUB, PDF, MOBI, AZW3, CBZ, CBR, FB2 e audio.");
    let end = name.rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default();
    let mut b = vec![];
    File::open(path)?.take(4096).read_to_end(&mut b)?;
    let at = |i: usize, s: &[u8]| b.get(i..i + s.len()) == Some(s);
    if at(0, b"PK\x03\x04") {
        let mut z = Pack::open(path)?;
        if z.names.iter().any(|n| n == "META-INF/container.xml") { return Ok("epub"); }
        if z.names.iter().any(|n| n.to_lowercase().ends_with(".fb2")) { return Ok("fb2"); }
        return if z.pictures().is_empty() { Err(no()) } else { Ok("cbz") };
    }
    if at(0, b"Rar!\x1a\x07") { return Ok("cbr"); }
    if at(60, b"BOOKMOBI") { return Ok(if end == "azw3" || end == "azw" && Mobi::open(path).is_ok_and(|m| m.version >= 8) { "azw3" } else { "mobi" }); }
    if at(4, b"ftyp") { return if end == "m4b" || at(8, b"M4B") { Ok("m4b") } else if end == "m4a" || at(8, b"M4A") { Ok("m4a") } else { Err(no()) }; }
    if b.len() > 2 && b[0] == 0xff && b[1] & 0xf6 == 0xf0 { return Ok("aac"); }
    if let Some((k, _)) = crate::archives::file_kind(&b) { return FORMATS.iter().map(|f| f.0).find(|f| *f == k).ok_or_else(no); }
    // some PDF have a few bytes before their beginning
    if b.windows(5).take(1024).any(|w| w == b"%PDF-") { return Ok("pdf"); }
    if markup::decode(&b).contains("<FictionBook") { return Ok("fb2"); }
    Err(no())
}

/// What was read: `item` as the library saves it, without the fields that are not there.
#[derive(Default)]
pub struct Info { pub item: Map<String, Value>, pub cover: Option<Vec<u8>>, pub locked: bool, pub secs: Option<i64> }

/// Reads what a file says of itself. A file that says nothing, or that cannot be understood, gives its name.
pub fn read(path: &Path, kind: &str, name: &str) -> Info {
    let mut i = match kind {
        "epub" => Epub::open(path).map(|mut e| e.info()),
        "cbz" => comic(path),
        "mobi" | "azw3" => Mobi::open(path).and_then(Mobi::info),
        "fb2" => fb2(path),
        "pdf" => Ok(crate::pdf::info(path)),
        k if heard(k) => crate::audio::info(path, k),
        _ => Ok(Info::default()),
    }.unwrap_or_default();
    i.item.retain(|_, v| !matches!(v, Value::Null) && *v != "" && *v != json!([]));
    i.cover = i.cover.filter(|c| c.len() <= 10 << 20 && crate::scrape::image_kind(c).is_some());
    if !["isbn13", "isbn10"].iter().any(|k| i.item.contains_key(*k)) { if let Some(n) = isbn::in_text(name, 9).into_iter().find_map(|x| x.1) { code(&mut i.item, &n); } }
    if !i.item.contains_key("titolo") { i.item.insert("titolo".into(), json!(title_of(name))); }
    let t = match kind { "cbz" | "cbr" => "fumetto", k if heard(k) => "audiolibro", _ => "libro" };
    i.item.entry("tipo_media").or_insert(json!(t));
    i
}
/// A name without its ending and with its spaces.
pub fn title_of(name: &str) -> String {
    let n = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let n = n.rsplit_once('.').filter(|(a, e)| !a.is_empty() && e.len() <= 5).map_or(n, |x| x.0);
    let t = text::collapse(&n.replace('_', " "));
    if t.is_empty() { "Senza titolo".into() } else { t.chars().take(300).collect() }
}
pub(crate) fn code(m: &mut Map<String, Value>, s: &str) {
    let s = s.trim().trim_start_matches("urn:").trim_start_matches("isbn:").trim_start_matches("ISBN:").trim_start_matches("ISBN");
    if let Some(i) = isbn::typed(s) { let (a, b) = isbn::variants(&i); if let Some(b) = b { m.insert("isbn13".into(), json!(b)); } else if let Some(a) = a { m.insert("isbn10".into(), json!(a)); } }
}
pub(crate) fn year(s: &str) -> Value { re!(r"\b(1[4-9]\d\d|20\d\d)\b").captures(s).and_then(|m| m[1].parse::<i64>().ok()).map_or(Value::Null, |n| json!(n)) }
pub(crate) fn who(names: impl IntoIterator<Item = (String, &'static str)>) -> Value {
    let mut out: Vec<Value> = vec![];
    for (n, r) in names {
        let n = crate::names::normalize(&text::collapse(&n));
        if !n.is_empty() && out.len() < 50 && !out.iter().any(|o| o["nome"] == n && o["ruolo"] == r) { out.push(json!({ "nome": n, "ruolo": r })); }
    }
    json!(out)
}

// ---- packs -------------------------------------------------------------------

/// A zip read with care: a name is only looked for among those it has, and a part stops where its limit is.
/// `spent`: the bytes that came out so far, of the parts that broke halfway too.
/// `over`: parts somebody is correcting, read instead of the ones in the file.
pub struct Pack { z: zip::ZipArchive<BufReader<File>>, pub names: Vec<String>, pub spent: u64, pub over: std::collections::HashMap<String, Vec<u8>> }
impl Pack {
    pub fn open(path: &Path) -> Res<Pack> {
        let z = zip::ZipArchive::new(BufReader::new(File::open(path)?)).map_err(|_| odd())?;
        if z.len() > ENTRIES { return Err(Error::new(413, "Il file è troppo grande.")); }
        let names = z.file_names().filter_map(|n| n.ok().map(|n| n.to_string())).collect();
        Ok(Pack { z, names, spent: 0, over: Default::default() })
    }
    pub fn get(&mut self, name: &str, most: u64) -> Res<Vec<u8>> {
        if let Some(b) = self.over.get(name) { self.spent += b.len() as u64; return if b.len() as u64 > most { Err(Error::new(413, "Il file è troppo grande.")) } else { Ok(b.clone()) }; }
        let f = self.z.by_name(name).map_err(|_| lost())?;
        let mut b = vec![];
        let done = f.take(most + 1).read_to_end(&mut b);
        self.spent += b.len() as u64;
        done.map_err(|_| odd())?;
        if b.len() as u64 > most { Err(Error::new(413, "Il file è troppo grande.")) } else { Ok(b) }
    }
    pub fn words(&mut self, name: &str) -> Res<String> { Ok(markup::decode(&self.get(name, WORDS)?)) }
    pub fn size(&mut self, name: &str) -> u64 { self.z.by_name(name).map_or(0, |f| f.size()) }
    /// The pictures in the order one turns the pages: 2 before 10.
    pub fn pictures(&mut self) -> Vec<String> {
        let mut v: Vec<String> = self.names.iter().filter(|n| { let l = n.to_lowercase(); !l.starts_with("__macosx") && !l.contains("/.") && [".jpg", ".jpeg", ".png", ".gif", ".webp"].iter().any(|e| l.ends_with(e)) }).cloned().collect();
        v.sort_by_key(|n| text::sort_key(n, false));
        v
    }
}

// ---- EPUB --------------------------------------------------------------------

pub struct Part { pub id: String, pub path: String, pub mime: String, pub props: String }
pub struct Epub { pub pack: Pack, pub opf_path: String, pub opf: El, pub parts: Vec<Part>, /** The parts to read, in order. */ pub spine: Vec<usize>, pub locked: bool }

/// Where `href` leads from the file `base`, inside the pack; what tries to go out of it leads nowhere.
pub fn joined(base: &str, href: &str) -> Option<String> {
    let href = href.split(['#', '?']).next().unwrap_or("");
    if href.contains(':') || href.starts_with("//") { return None; }
    let href = url_plain(href);
    let mut v: Vec<&str> = if href.starts_with('/') { vec![] } else { base.rsplit_once('/').map_or(vec![], |b| b.0.split('/').collect()) };
    for p in href.split('/') { match p { "" | "." => {} ".." => { v.pop()?; } p => v.push(p) } }
    Some(v.join("/"))
}
pub fn url_plain(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        match (b[i], b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok())) { (b'%', Some(n)) => { out.push(n); i += 3; } (n, _) => { out.push(n); i += 1; } }
    }
    String::from_utf8_lossy(&out).into_owned()
}

impl Epub {
    pub fn open(path: &Path) -> Res<Epub> {
        let mut pack = Pack::open(path)?;
        let c = markup::parse(&pack.words("META-INF/container.xml").map_err(|_| odd())?, false);
        let opf_path = c.find("rootfile").and_then(|r| r.attr("full-path")).map(String::from).or_else(|| pack.names.iter().find(|n| n.ends_with(".opf")).cloned()).ok_or_else(odd)?;
        let opf = markup::parse(&pack.words(&opf_path).map_err(|_| odd())?, false);
        let mut parts: Vec<Part> = vec![];
        for i in opf.find("manifest").map(|m| m.all("item")).unwrap_or_default().into_iter().take(ENTRIES) {
            let Some(path) = i.attr("href").and_then(|h| joined(&opf_path, h)) else { continue };
            parts.push(Part { id: i.attr("id").unwrap_or("").into(), path, mime: i.attr("media-type").unwrap_or("").into(), props: i.attr("properties").unwrap_or("").into() });
        }
        let at: std::collections::HashMap<&str, usize> = parts.iter().enumerate().map(|(n, p)| (p.id.as_str(), n)).collect();
        // a chapter named twice is read once
        let mut seen = std::collections::HashSet::new();
        let spine = opf.find("spine").map(|s| s.all("itemref")).unwrap_or_default().into_iter().filter_map(|i| at.get(i.attr("idref")?).copied()).filter(|i| seen.insert(parts[*i].path.clone())).take(CHAPTERS).collect();
        // fonts that are only scrambled do not lock a book
        let locked = pack.words("META-INF/encryption.xml").is_ok_and(|s| markup::parse(&s, false).all("EncryptedData").iter().any(|d| d.find("EncryptionMethod").and_then(|m| m.attr("Algorithm")).is_none_or(|a| !["http://www.idpf.org/2008/embedding", "http://ns.adobe.com/pdf/enc#RC"].contains(&a))));
        Ok(Epub { pack, opf_path, opf, parts, spine, locked })
    }
    pub fn info(&mut self) -> Info {
        let item = opf_item(&self.opf);
        let cover = self.cover_path().and_then(|p| self.pack.get(&p, PICTURE).ok());
        Info { item, cover, locked: self.locked, secs: None }
    }
    pub fn cover_path(&mut self) -> Option<String> {
        let picture = |p: &&Part| p.mime.starts_with("image/") && p.mime != "image/svg+xml";
        if let Some(p) = self.parts.iter().filter(picture).find(|p| p.props.split_whitespace().any(|x| x == "cover-image")) { return Some(p.path.clone()); }
        let named = self.opf.all("meta").into_iter().find(|m| m.attr("name") == Some("cover")).and_then(|m| m.attr("content"));
        if let Some(p) = named.and_then(|n| self.parts.iter().filter(picture).find(|p| p.id == n || p.path.ends_with(n))) { return Some(p.path.clone()); }
        if let Some(p) = self.parts.iter().filter(picture).find(|p| p.id.to_lowercase().contains("cover") || p.path.to_lowercase().contains("cover")) { return Some(p.path.clone()); }
        // the first page of many books is nothing but the cover
        let first = self.parts[*self.spine.first()?].path.clone();
        let page = markup::parse(&self.pack.words(&first).ok()?, true);
        let src = page.find("img").and_then(|i| i.attr("src")).or(page.find("image").and_then(|i| i.attr("href")))?;
        joined(&first, src)
    }
}

/// What the description of an EPUB, or a file .opf beside a book, says.
pub fn opf_item(opf: &El) -> Map<String, Value> {
    let mut m = Map::new();
    let Some(d) = opf.find("metadata") else { return m };
    let metas = d.all("meta");
    let meta = |n: &str| metas.iter().find(|x| x.attr("name") == Some(n)).and_then(|x| x.attr("content")).map(String::from);
    // EPUB 3 says it in elements that point to the ones they are about
    let about = |id: Option<&str>, prop: &str| { let id = format!("#{}", id?); metas.iter().find(|x| x.attr("refines") == Some(&id) && x.attr("property") == Some(prop)).map(|x| x.said()) };
    let titles = d.all("title");
    let main = titles.iter().find(|t| about(t.attr("id"), "title-type").as_deref() == Some("main")).or(titles.first());
    if let Some(t) = main { m.insert("titolo".into(), json!(t.said())); }
    if let Some(t) = titles.iter().find(|t| about(t.attr("id"), "title-type").as_deref() == Some("subtitle")) { m.insert("sottotitolo".into(), json!(t.said())); }
    let role = |e: &El, or: &'static str| match e.attr("role").map(String::from).or_else(|| about(e.attr("id"), "role")).as_deref() { Some("trl") => "traduttore", Some("ill") => "illustratore", Some("edt") => "curatore", Some("aut") => "principale", Some(_) => "", None => or };
    let people = d.all("creator").into_iter().map(|e| (e.said(), role(e, "principale"))).chain(d.all("contributor").into_iter().map(|e| (e.said(), role(e, "")))).filter(|x| !x.1.is_empty());
    m.insert("autori".into(), who(people));
    for i in d.all("identifier") { if !m.contains_key("isbn13") && !m.contains_key("isbn10") { code(&mut m, &i.said()); } }
    m.insert("editori".into(), json!(d.all("publisher").iter().map(|p| p.said()).filter(|p| !p.is_empty()).take(3).map(|p| json!({ "nome": p })).collect::<Vec<_>>()));
    let when = d.all("date").iter().find(|x| x.attr("event").is_none_or(|e| e == "publication")).map(|x| x.said()).unwrap_or_default();
    // Calibre writes the year 101 where it knows none
    m.insert("anno_pubblicazione".into(), year(&when));
    if let Some(l) = d.find("language").map(|l| l.said()) { m.insert("lingua".into(), json!(crate::lang::normalize(&l))); }
    if let Some(x) = d.find("description") { m.insert("descrizione".into(), json!(text::html_to_plain(&x.text()))); }
    m.insert("parole_chiave".into(), json!(d.all("subject").iter().map(|s| s.said().replace(',', " ")).filter(|s| !s.is_empty()).take(30).collect::<Vec<_>>().join(", ")));
    let own = metas.iter().find(|x| x.attr("property") == Some("belongs-to-collection"));
    if let Some(s) = meta("calibre:series").or(own.map(|x| x.said())).filter(|s| !s.trim().is_empty()) {
        m.insert("collana".into(), json!(text::collapse(&s)));
        if let Some(n) = meta("calibre:series_index").or(own.and_then(|x| about(x.attr("id"), "group-position"))) { m.insert("numero_serie".into(), json!(number(&n))); }
    }
    m
}
/// "3.0" is the third.
pub fn number(s: &str) -> String { s.trim().parse::<f64>().map_or(s.trim().chars().take(20).collect(), |n| n.to_string()) }

// ---- comics ------------------------------------------------------------------

fn comic(path: &Path) -> Res<Info> {
    let mut z = Pack::open(path)?;
    let (pics, mut m) = (z.pictures(), Map::new());
    if let Some(x) = z.names.iter().find(|n| n.to_lowercase().ends_with("comicinfo.xml")).cloned().and_then(|n| z.words(&n).ok()) {
        let x = markup::parse(&x, false);
        let s = |k: &str| x.find(k).map(|e| e.said()).filter(|s| !s.is_empty());
        let (series, n) = (s("Series"), s("Number"));
        if let Some(t) = s("Title").or(series.clone().map(|a| n.as_ref().map_or(a.clone(), |n| format!("{a} {n}")))) { m.insert("titolo".into(), json!(t)); }
        m.insert("collana".into(), json!(series)); m.insert("numero_serie".into(), json!(n.map(|n| number(&n))));
        let list = |k: &str, r: &'static str| s(k).map(|l| l.split(',').map(|n| (n.to_string(), r)).collect::<Vec<_>>()).unwrap_or_default();
        m.insert("autori".into(), who([list("Writer", "principale"), list("Penciller", "disegnatore"), list("Inker", "inchiostratore"), list("Colorist", "colorista"), list("Letterer", "letterista"), list("Editor", "curatore"), list("Translator", "traduttore")].concat()));
        if let Some(p) = s("Publisher") { m.insert("editori".into(), json!([{ "nome": p }])); }
        m.insert("anno_pubblicazione".into(), year(&s("Year").unwrap_or_default()));
        m.insert("descrizione".into(), json!(s("Summary")));
        if let Some(l) = s("LanguageISO") { m.insert("lingua".into(), json!(crate::lang::normalize(&l))); }
        if let Some(g) = s("GTIN") { code(&mut m, &g); }
    }
    if !pics.is_empty() { m.insert("numero_pagine".into(), json!(pics.len())); }
    let cover = pics.first().and_then(|p| z.get(p, PICTURE).ok());
    Ok(Info { item: m, cover, ..Info::default() })
}

// ---- Mobipocket and Kindle -----------------------------------------------------

pub struct Mobi { f: File, at: Vec<u32>, head: Vec<u8>, pub version: u32, size: u64 }
impl Mobi {
    pub fn open(path: &Path) -> Res<Mobi> {
        let mut f = File::open(path)?;
        let size = f.metadata()?.len();
        let mut h = [0u8; 78];
        f.read_exact(&mut h).map_err(|_| odd())?;
        let n = u16::from_be_bytes([h[76], h[77]]) as usize;
        let mut t = vec![0u8; n * 8];
        f.read_exact(&mut t).map_err(|_| odd())?;
        let at = t.chunks(8).map(|c| u32::from_be_bytes([c[0], c[1], c[2], c[3]])).collect();
        let mut m = Mobi { f, at, head: vec![], version: 0, size };
        m.head = m.record(0).ok_or_else(odd)?;
        if m.head.get(16..20) != Some(b"MOBI") { return Err(odd()); }
        m.version = m.n(36);
        Ok(m)
    }
    fn n(&self, i: usize) -> u32 { self.head.get(i..i + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]])) }
    fn record(&mut self, i: usize) -> Option<Vec<u8>> {
        let from = *self.at.get(i)? as u64;
        let to = self.at.get(i + 1).map_or(self.size, |x| *x as u64);
        let len = to.checked_sub(from).filter(|n| *n <= PICTURE)?;
        self.f.seek(SeekFrom::Start(from)).ok()?;
        let mut b = vec![];
        self.f.by_ref().take(len).read_to_end(&mut b).ok()?;
        Some(b)
    }
    fn info(mut self) -> Res<Info> {
        let utf = self.n(28) == 65001;
        let say = |b: &[u8]| if utf { String::from_utf8_lossy(b).into_owned() } else { encoding_rs::WINDOWS_1252.decode_without_bom_handling(b).0.into_owned() };
        let locked = self.head.get(12..14).is_some_and(|b| b != [0, 0]);
        let (from, len) = (self.n(84) as usize, self.n(88) as usize);
        let mut m = Map::new();
        if let Some(b) = from.checked_add(len).and_then(|to| self.head.get(from..to)) { m.insert("titolo".into(), json!(text::collapse(&say(b)))); }
        let (mut people, mut words, mut cover) = (vec![], vec![], None);
        if self.n(128) & 0x40 != 0 {
            let mut i = 16usize.saturating_add(self.n(20) as usize);
            if self.head.get(i..i.saturating_add(4)) == Some(b"EXTH") {
                let many = self.n(i + 8).min(2000);
                i += 12;
                for _ in 0..many {
                    let (k, l) = (self.n(i), self.n(i + 4) as usize);
                    let Some(b) = i.checked_add(l).filter(|_| l >= 8).and_then(|to| self.head.get(i + 8..to)) else { break };
                    let s = text::collapse(&say(b));
                    match k {
                        100 => people.extend(s.split(['&', ';']).map(|n| (n.to_string(), "principale"))),
                        101 => { m.insert("editori".into(), json!([{ "nome": s }])); }
                        103 => { m.insert("descrizione".into(), json!(text::html_to_plain(&s))); }
                        104 => code(&mut m, &s),
                        105 => words.push(s.replace([',', ';'], " ")),
                        106 => { m.insert("anno_pubblicazione".into(), year(&s)); }
                        201 => cover = b.get(..4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]])),
                        503 => { m.insert("titolo".into(), json!(s)); }
                        524 => { m.insert("lingua".into(), json!(crate::lang::normalize(&s))); }
                        _ => {}
                    }
                    i += l;
                }
            }
        }
        m.insert("autori".into(), who(people));
        m.insert("parole_chiave".into(), json!(words.join(", ")));
        let first = self.n(108) as usize;
        let cover = cover.filter(|c| *c != u32::MAX).and_then(|c| self.record(first.checked_add(c as usize)?));
        Ok(Info { item: m, cover, locked, secs: None })
    }
}

// ---- FictionBook ---------------------------------------------------------------

/// The text of a FictionBook, zipped or not.
pub fn fb2_words(path: &Path) -> Res<String> {
    let mut b = [0u8; 2];
    let _ = File::open(path)?.read(&mut b)?;
    if &b == b"PK" { let mut z = Pack::open(path)?; let n = z.names.iter().find(|n| n.to_lowercase().ends_with(".fb2")).cloned().ok_or_else(odd)?; return Ok(markup::decode(&z.get(&n, 100 << 20)?)); }
    if std::fs::metadata(path)?.len() > 100 << 20 { return Err(Error::new(413, "Il file è troppo grande.")); }
    Ok(markup::decode(&std::fs::read(path)?))
}
fn fb2(path: &Path) -> Res<Info> {
    use base64::Engine;
    let x = markup::parse(&fb2_words(path)?, false);
    let mut m = Map::new();
    let d = x.find("description").ok_or_else(odd)?;
    let (title, publ) = (d.find("title-info").ok_or_else(odd)?, d.find("publish-info"));
    let s = |e: &El, k: &str| e.find(k).map(|e| e.said()).filter(|s| !s.is_empty());
    let name = |e: &El| ["first-name", "middle-name", "last-name"].iter().filter_map(|k| s(e, k)).collect::<Vec<_>>().join(" ");
    m.insert("titolo".into(), json!(s(title, "book-title")));
    m.insert("autori".into(), who(title.els().filter(|e| e.is("author")).map(|e| (name(e), "principale")).chain(title.els().filter(|e| e.is("translator")).map(|e| (name(e), "traduttore")))));
    m.insert("descrizione".into(), json!(s(title, "annotation")));
    if let Some(l) = s(title, "lang") { m.insert("lingua".into(), json!(crate::lang::normalize(&l))); }
    if let Some(q) = title.find("sequence") { m.insert("collana".into(), json!(q.attr("name"))); m.insert("numero_serie".into(), json!(q.attr("number").map(number))); }
    if let Some(p) = publ {
        if let Some(e) = s(p, "publisher") { m.insert("editori".into(), json!([{ "nome": e }])); }
        m.insert("anno_pubblicazione".into(), year(&s(p, "year").unwrap_or_default()));
        if let Some(i) = s(p, "isbn") { code(&mut m, &i); }
    }
    let id = title.find("coverpage").and_then(|c| c.find("image")).and_then(|i| i.attr("href")).map(|h| h.trim_start_matches('#').to_string());
    let cover = id.and_then(|id| x.all("binary").into_iter().find(|b| b.attr("id") == Some(&id)).and_then(|b| base64::engine::general_purpose::STANDARD.decode(b.text().split_whitespace().collect::<String>()).ok()));
    Ok(Info { item: m, cover, ..Info::default() })
}
