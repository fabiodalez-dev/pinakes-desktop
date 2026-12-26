//! What is known of a book, written into its EPUB. A file is never changed where it is: a new one is made, read again and
//! compared, and only then it takes the place of the other, which is kept until somebody says otherwise.
use crate::{catalog, digital, ebook::{self, Epub}, isbn, lang, markup::{self, El, Node}, routes, text, App, Error, Reply, Res};
use rusqlite::params;
use serde_json::{json, Map, Value};
use std::{collections::{HashMap, HashSet}, fs::File, io::{BufReader, Write}, path::Path};

const FIELDS: [&str; 11] = ["titolo", "sottotitolo", "autori", "editori", "anno_pubblicazione", "lingua", "collana", "parole_chiave", "isbn", "descrizione", "copertina"];
/// The parts people have in a book that an EPUB can say and be read again.
const PARTS: [(&str, &str); 4] = [("principale", "aut"), ("traduttore", "trl"), ("illustratore", "ill"), ("curatore", "edt")];

fn odd() -> Error { Error::new(422, "Il file è illeggibile o danneggiato.") }
pub fn old() -> Error { Error::new(422, "Questo EPUB ha una struttura che non può essere modificata.") }

// ---- a new file ------------------------------------------------------------------

/// The pack `from` once more, with these parts instead of its own. The others pass as they are, not even unpacked.
fn again(from: &Path, to: &Path, parts: &[(String, Vec<u8>)]) -> Res<()> {
    let bad = |_| odd();
    let mut z = zip::ZipArchive::new(BufReader::new(File::open(from)?)).map_err(bad)?;
    let mut out = zip::ZipWriter::new(std::fs::OpenOptions::new().write(true).create_new(true).open(to)?);
    let how = |m| zip::write::SimpleFileOptions::default().compression_method(m).large_file(false);
    // who reads an EPUB looks for this first, and not compressed
    out.start_file("mimetype", how(zip::CompressionMethod::Stored)).map_err(bad)?;
    out.write_all(b"application/epub+zip")?;
    let mut seen: HashSet<String> = ["mimetype".to_string()].into();
    for i in 0..z.len() {
        let f = z.by_index_raw(i).map_err(bad)?;
        let name = f.name().map_err(bad)?.to_string();
        if !seen.insert(name.clone()) { continue; }
        match parts.iter().find(|p| p.0 == name) {
            Some(p) => { drop(f); out.start_file(name, how(zip::CompressionMethod::Deflated)).map_err(bad)?; out.write_all(&p.1)?; }
            None => out.raw_copy_file(f).map_err(bad)?,
        }
    }
    for p in parts.iter().filter(|p| !seen.contains(&p.0)) { out.start_file(&p.0, how(zip::CompressionMethod::Deflated)).map_err(bad)?; out.write_all(&p.1)?; }
    out.finish().map_err(bad)?.sync_all()?;
    Ok(())
}
/// Reads a new file as if it came from outside: what was written is there, and the rest is what it was.
fn checked(from: &Path, to: &Path, parts: &[(String, Vec<u8>)]) -> Res<()> {
    let lost = || Error::new(500, "Il nuovo file non corrisponde a quanto scritto: l’originale resta com’era.");
    let sums = |p: &Path| -> Res<HashMap<String, (u32, u64)>> {
        let mut z = zip::ZipArchive::new(BufReader::new(File::open(p)?)).map_err(|_| odd())?;
        (0..z.len()).map(|i| { let f = z.by_index_raw(i).map_err(|_| odd())?; Ok((f.name().map_err(|_| odd())?.to_string(), (f.crc32(), f.size()))) }).collect()
    };
    let (was, now) = (sums(from)?, sums(to)?);
    if was.iter().any(|(n, x)| n != "mimetype" && !parts.iter().any(|p| p.0 == *n) && now.get(n) != Some(x)) { return Err(lost()); }
    let mut e = Epub::open(to)?;
    for p in parts { if e.pack.get(&p.0, p.1.len() as u64)? != p.1 { return Err(lost()); } }
    if ebook::kind(to, "x.epub")? != "epub" || e.spine.len() != Epub::open(from)?.spine.len() { return Err(lost()); }
    Ok(())
}
/// Gives a file new parts. The one that was there stays as the original, unless an older original is already kept; one that is
/// only linked stays where it is, and from now on the library has its own.
pub fn save(app: &App, f: &Value, parts: &[(String, Vec<u8>)]) -> Res<()> {
    let from = digital::there(app, f)?;
    digital::room(&digital::folder(app), std::fs::metadata(&from)?.len() + parts.iter().map(|p| p.1.len() as u64).sum::<u64>())?;
    adopt(app, f, |to| { again(&from, to, parts)?; checked(&from, to, parts) })
}
/// The new file, made by `make`, takes the place of the one that was there.
pub fn adopt(app: &App, f: &Value, make: impl FnOnce(&Path) -> Res<()>) -> Res<()> {
    let name = digital::fresh(f["libro_id"].as_i64().unwrap_or(0), "epub");
    let (to, part) = (digital::folder(app).join(&name), digital::folder(app).join(format!("{name}.parte")));
    let done = make(&part).and_then(|()| digital::look(&part, "x.epub")).and_then(|seen| {
        std::fs::rename(&part, &to)?;
        let c = app.db();
        // somebody else may have changed it in the meantime
        let n = c.execute("UPDATE main.digitali SET originale = coalesce(originale, posto), posto = ?, collegato = 0, dimensione = ?, impronta = ? WHERE id = ? AND posto = ?", params![name, seen.size as i64, seen.print, f["id"].as_i64(), f["posto"].as_str()])?;
        if n == 0 { return Err(Error::new(409, "Il file è stato modificato nel frattempo: riapri la pagina.")); }
        digital::tidy(app, &c);
        Ok(())
    });
    if done.is_err() { let _ = std::fs::remove_file(&part); if digital::one(&app.db(), f["id"].as_i64().unwrap_or(0)).is_ok_and(|x| x["posto"] != name.as_str()) { let _ = std::fs::remove_file(&to); } }
    done
}
/// Puts the original back in its place, or lets go of it.
pub fn original(app: &App, f: &Value, back: bool) -> Res<()> {
    let was = f["originale"].as_str().ok_or_else(digital::gone)?;
    let id = f["id"].as_i64();
    if back {
        let link = !digital::is_file(was);
        let p = if link { was.into() } else { digital::folder(app).join(was) };
        let seen = digital::look(&p, "x.epub")?;
        app.db().execute("UPDATE main.digitali SET posto = originale, collegato = ?, originale = NULL, dimensione = ?, impronta = ? WHERE id = ?", params![link, seen.size as i64, seen.print, id])?;
    } else { app.db().execute("UPDATE main.digitali SET originale = NULL WHERE id = ?", [id])?; }
    digital::tidy(app, &app.db());
    if back { crate::edit::realign(app, id.unwrap_or(0)); }
    Ok(())
}

// ---- the description of a book -----------------------------------------------------

/// A document that can be written again without losing anything of it.
pub fn whole(s: &str, html: bool) -> Res<El> {
    if s.contains("<!ENTITY") { return Err(old()); }
    markup::parse_whole(s, html).ok_or_else(old)
}
/// The words of a document, which says in what alphabet it is written.
pub fn written(e: &El) -> Vec<u8> {
    let s = e.inside();
    let s = s.trim_start_matches('\u{feff}').trim_start();
    let body = if s.starts_with("<?xml") { s.find("?>").map_or("", |i| &s[i + 2..]) } else { s };
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>{}{body}", if body.starts_with('\n') { "" } else { "\n" }).into_bytes()
}
fn made(name: &str, words: &str, attrs: &[(&str, &str)]) -> El { attrs.iter().fold(El::with(name, words), |e, a| e.set(a.0, a.1)) }
/// Takes elements away, with what refines them.
fn drop_all(m: &mut El, gone: impl Fn(&El) -> bool) {
    let ids: Vec<String> = m.els().filter(|e| gone(e)).filter_map(|e| e.attr("id").map(|i| format!("#{i}"))).collect();
    m.kids.retain(|k| !matches!(k, Node::El(e) if gone(e) || e.attr("refines").is_some_and(|r| ids.iter().any(|i| i == r))));
}
fn text_of(v: &Value, k: &str) -> String { match &v[k] { Value::String(s) => s.trim().into(), Value::Number(n) => n.to_string(), _ => String::new() } }
fn thirteen(b: &Value) -> String { ["isbn13", "isbn10"].iter().find_map(|k| b[*k].as_str()).map(|i| isbn::variants(i).1.unwrap_or_else(|| i.into())).unwrap_or_default() }
fn words(b: &Value) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for w in b["parole_chiave"].as_str().unwrap_or("").split(',').chain(b["tag"].as_array().into_iter().flatten().filter_map(|t| t["nome"].as_str())).map(text::collapse) { if !w.is_empty() && !v.iter().any(|x| x.to_lowercase() == w.to_lowercase()) { v.push(w); } }
    v
}
fn people(b: &Value) -> Vec<(String, &'static str)> {
    b["autori"].as_array().into_iter().flatten().filter_map(|a| { let r = a["ruolo"].as_str().map(|r| if r == "co-autore" { "principale" } else { r })?; Some((a["nome"].as_str()?.to_string(), PARTS.iter().find(|p| p.0 == r)?.0)) }).collect()
}
/// What a field says, as somebody compares it.
fn said(b: &Value, k: &str) -> Value {
    match k {
        "autori" => json!(people(b).iter().map(|(n, r)| json!({ "nome": n, "ruolo": r })).collect::<Vec<_>>()),
        "editori" => json!(b["editori"].as_array().into_iter().flatten().filter_map(|e| e["nome"].as_str()).collect::<Vec<_>>().join(", ")),
        "collana" => json!([text_of(b, "collana"), text_of(b, "numero_serie")].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" ")),
        "lingua" => json!(text_of(b, "lingua").split(',').next().unwrap_or("").trim()),
        "parole_chiave" => json!(words(b).join(", ")),
        "isbn" => json!(thirteen(b)),
        k => json!(text_of(b, k)),
    }
}
fn same(k: &str, a: &Value, b: &Value) -> bool {
    let plain = |v: &Value| text::collapse(v.as_str().unwrap_or(""));
    match k {
        "autori" => a == b,
        "parole_chiave" => { let set = |v: &Value| plain(v).to_lowercase().split(", ").map(String::from).collect::<HashSet<_>>(); set(a) == set(b) }
        _ => plain(a) == plain(b),
    }
}
fn empty(v: &Value) -> bool { v.as_str().is_some_and(str::is_empty) || v.as_array().is_some_and(Vec::is_empty) }

/// Writes in a description the fields asked for, as this item has them. The rest stays as it was.
fn put(opf: &mut El, b: &Value, on: &[&str]) -> Res<()> {
    let three = opf.find("package").and_then(|p| p.attr("version")).is_some_and(|v| v.starts_with('3'));
    let unique = opf.find("package").and_then(|p| p.attr("unique-identifier")).unwrap_or("").to_string();
    if opf.find("dc-metadata").is_some() { return Err(old()); }
    let m = opf.find_mut("metadata").ok_or_else(old)?;
    let dc = m.find("title").and_then(|t| t.name.rsplit_once(':').map(|n| n.0.to_string())).unwrap_or_else(|| "dc".into());
    if !m.attrs.iter().any(|a| a.0 == format!("xmlns:{dc}")) && m.find("title").is_none() { m.put(&format!("xmlns:{dc}"), "http://purl.org/dc/elements/1.1/"); }
    if !three { m.put("xmlns:opf", "http://www.idpf.org/2007/opf"); }
    let el = |n: &str, s: &str, a: &[(&str, &str)]| Node::El(made(&format!("{dc}:{n}"), s, a));
    let refine = |id: &str, what: &str, s: &str, a: &[(&str, &str)]| Node::El([&[("refines", format!("#{id}").as_str()), ("property", what)][..], a].concat().iter().fold(El::with("meta", s), |e, a| e.set(a.0, a.1)));
    let subtitles: Vec<String> = m.all("meta").iter().filter(|x| x.attr("property") == Some("title-type") && x.said() == "subtitle").filter_map(|x| x.attr("refines").map(|r| r.trim_start_matches('#').to_string())).collect();
    for k in on {
        let v = said(b, k);
        if empty(&v) { continue; }
        let s = v.as_str().unwrap_or("");
        match *k {
            "titolo" => {
                let main = |e: &El| e.is("title") && !e.attr("id").is_some_and(|i| subtitles.iter().any(|x| x == i));
                if m.els().any(main) { m.els_mut().find(|e| main(e)).unwrap().kids = vec![Node::Text(s.into())]; } else { m.kids.push(el("title", s, &[])); }
            }
            "sottotitolo" if three => {
                drop_all(m, |e| e.is("title") && e.attr("id").is_some_and(|i| subtitles.iter().any(|x| x == i)));
                m.kids.extend([el("title", s, &[("id", "pk-sottotitolo")]), refine("pk-sottotitolo", "title-type", "subtitle", &[])]);
            }
            "autori" => {
                // who made the file, and not the book, stays
                let role = |m: &El, e: &El| e.attr("role").map(String::from).or_else(|| { let id = format!("#{}", e.attr("id")?); m.els().find(|x| x.attr("refines") == Some(&id) && x.attr("property") == Some("role")).map(|x| x.said()) });
                let mine: Vec<bool> = m.els().map(|e| e.is("creator") || e.is("contributor") && role(m, e).is_some_and(|r| PARTS.iter().any(|p| p.1 == r))).collect();
                for (e, _) in m.els_mut().zip(mine).filter(|x| x.1) { e.put("pk-via", "1"); }
                drop_all(m, |e| e.attr("pk-via").is_some());
                for (n, (name, r)) in people(b).iter().enumerate() {
                    let (id, code, what) = (format!("pk-persona-{n}"), PARTS.iter().find(|p| p.0 == *r).map_or("aut", |p| p.1), if *r == "principale" { "creator" } else { "contributor" });
                    if three { m.kids.extend([el(what, name, &[("id", &id)]), refine(&id, "role", code, &[("scheme", "marc:relators")])]); } else { m.kids.push(el(what, name, &[("opf:role", code)])); }
                }
            }
            "editori" => { drop_all(m, |e| e.is("publisher")); for e in b["editori"].as_array().into_iter().flatten().filter_map(|e| e["nome"].as_str()) { m.kids.push(el("publisher", e, &[])); } }
            "anno_pubblicazione" => { drop_all(m, |e| e.is("date") && e.attr("event").is_none_or(|x| x == "publication")); m.kids.push(el("date", s, &[])); }
            "lingua" => { drop_all(m, |e| e.is("language")); for l in text_of(b, "lingua").split(',').map(|l| lang::code(l.trim())) { m.kids.push(el("language", &l, &[])); } }
            "collana" => {
                drop_all(m, |e| matches!(e.attr("name"), Some("calibre:series" | "calibre:series_index")) || e.attr("property") == Some("belongs-to-collection"));
                let (name, n) = (text_of(b, "collana"), text_of(b, "numero_serie"));
                m.kids.push(Node::El(El::new("meta").set("name", "calibre:series").set("content", &name)));
                if !n.is_empty() { m.kids.push(Node::El(El::new("meta").set("name", "calibre:series_index").set("content", &n))); }
                if three {
                    m.kids.extend([Node::El(made("meta", &name, &[("property", "belongs-to-collection"), ("id", "pk-collana")])), refine("pk-collana", "collection-type", "series", &[])]);
                    if !n.is_empty() { m.kids.push(refine("pk-collana", "group-position", &n, &[])); }
                }
            }
            "parole_chiave" => { drop_all(m, |e| e.is("subject")); for w in words(b) { m.kids.push(el("subject", &w, &[])); } }
            "isbn" => {
                // the number the file is known by also opens its fonts: it stays, and the right one comes before it
                drop_all(m, |e| { let mut x = Map::new(); ebook::code(&mut x, &e.said()); e.is("identifier") && !x.is_empty() && e.attr("id") != Some(&unique) });
                m.kids.insert(0, if three { el("identifier", &format!("urn:isbn:{s}"), &[]) } else { el("identifier", s, &[("opf:scheme", "ISBN")]) });
            }
            "descrizione" => { drop_all(m, |e| e.is("description")); m.kids.push(el("description", s, &[])); }
            _ => {}
        }
    }
    if three {
        drop_all(m, |e| e.attr("property") == Some("dcterms:modified") && e.attr("refines").is_none());
        m.kids.push(Node::El(made("meta", &chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(), &[("property", "dcterms:modified")])));
    }
    Ok(())
}
/// The description of a book that has been corrected: EPUB 3 wants to know when.
pub fn dated(e: &Epub) -> Option<Vec<u8>> {
    if !e.opf.find("package")?.attr("version")?.starts_with('3') { return None; }
    let mut opf = whole(&e.opf.inside(), false).ok()?;
    put(&mut opf, &Value::Null, &[]).ok()?;
    Some(written(&opf))
}
/// Puts a picture on the cover: in the place of the one there is, or as a new part.
pub fn cover(e: &mut Epub, opf: &mut El, img: &[u8]) -> Res<(String, Vec<u8>)> {
    if let Some(p) = e.cover_path() {
        // the pages that show it ask for it by this name, and expect this kind
        let png = e.parts.iter().find(|x| x.path == p).map_or(p.to_lowercase().ends_with(".png"), |x| x.mime == "image/png");
        return Ok((p, crate::pictures::as_kind(img, png).ok_or_else(odd)?));
    }
    let dir = e.opf_path.rsplit_once('/').map_or(String::new(), |d| format!("{}/", d.0));
    let name = (0..100).map(|n| if n == 0 { "copertina.jpg".to_string() } else { format!("copertina-{n}.jpg") }).find(|n| !e.pack.names.contains(&format!("{dir}{n}"))).ok_or_else(odd)?;
    opf.find_mut("manifest").ok_or_else(old)?.kids.push(Node::El(El::new("item").set("id", "pk-copertina").set("href", &name).set("media-type", "image/jpeg").set("properties", "cover-image")));
    let m = opf.find_mut("metadata").ok_or_else(old)?;
    drop_all(m, |x| x.attr("name") == Some("cover"));
    m.kids.push(Node::El(El::new("meta").set("name", "cover").set("content", "pk-copertina")));
    Ok((format!("{dir}{name}"), crate::pictures::as_kind(img, false).ok_or_else(odd)?))
}

fn picture(app: &App, b: &Value) -> Option<Vec<u8>> { b["copertina"].as_str().filter(|n| crate::exchange::safe_name(n)).and_then(|n| std::fs::read(app.dir.join("copertine").join(n)).ok()) }
/// What the library and a file say of the same book, side by side.
pub fn compare(app: &App, f: &Value) -> Res<Value> {
    let (p, k) = (digital::there(app, f)?, f["formato"].as_str().unwrap_or(""));
    let b = catalog::get(&app.db(), f["libro_id"].as_i64().unwrap_or(0))?;
    let i = ebook::read(&p, k, f["nome"].as_str().unwrap_or(""));
    let there = Value::Object(i.item);
    let three = k == "epub" && Epub::open(&p).is_ok_and(|e| e.opf.find("package").and_then(|p| p.attr("version")).is_some_and(|v| v.starts_with('3')));
    let rows: Vec<Value> = FIELDS.iter().filter(|k| **k != "copertina").filter_map(|k| {
        let (a, z) = (said(&b, k), said(&there, k));
        if empty(&a) && empty(&z) { return None; }
        Some(json!({ "campo": k, "biblioteca": a, "file": z, "uguale": same(k, &a, &z), "nel_file": !empty(&a) && (*k != "sottotitolo" || three), "nella_biblioteca": !empty(&z) }))
    }).collect();
    let (mine, its) = (picture(app, &b).as_deref().and_then(crate::pictures::preview), i.cover.as_deref().and_then(crate::pictures::preview));
    Ok(json!({ "id": f["id"], "nome": f["nome"], "libro_id": f["libro_id"], "titolo": b["titolo"], "campi": rows, "copertine": { "uguale": mine == its, "biblioteca": mine, "file": its },
        "modificabile": k == "epub" && f["protetto"] == 0, "protetto": f["protetto"], "collegato": f["collegato"], "originale": !f["originale"].is_null(), "in_modifica": crate::program::bench(app, f["id"].as_i64().unwrap_or(0)).is_file() }))
}
/// Carries the fields chosen, one way and the other.
pub fn settle(app: &App, f: &Value, b: &Value) -> Res<Value> {
    let list = |k: &str| -> Vec<&str> { b[k].as_array().into_iter().flatten().filter_map(Value::as_str).filter_map(|x| FIELDS.iter().find(|f| **f == x).copied()).collect() };
    let (out, inn) = (list("nel_file"), list("nella_biblioteca"));
    if out.iter().any(|x| inn.contains(x)) { return Err(Error::new(422, "Valore non valido.")); }
    let (p, book) = (digital::there(app, f)?, f["libro_id"].as_i64().unwrap_or(0));
    let item = catalog::get(&app.db(), book)?;
    let was = ebook::read(&p, f["formato"].as_str().unwrap_or(""), f["nome"].as_str().unwrap_or(""));
    if !out.is_empty() {
        if f["formato"] != "epub" { return Err(Error::new(422, "Solo gli EPUB possono essere modificati.")); }
        let mut e = Epub::open(&p)?;
        if e.locked { return Err(Error::new(422, "Protetto da DRM: si apre solo con il programma del venditore.")); }
        let mut opf = whole(&e.pack.words(&e.opf_path.clone())?, false)?;
        put(&mut opf, &item, &out)?;
        let mut parts = vec![];
        if out.contains(&"copertina") { parts.push(cover(&mut e, &mut opf, &picture(app, &item).ok_or_else(digital::gone)?)?); }
        parts.push((e.opf_path.clone(), written(&opf)));
        // read again before it is a file: what was asked for is what it says
        let now = Value::Object(ebook::opf_item(&markup::parse(&markup::decode(&parts[parts.len() - 1].1), false)));
        for k in out.iter().filter(|k| **k != "copertina") { let v = said(&item, k); if !(empty(&v) || same(k, &v, &said(&now, k)) || *k == "autori" && people(&now).len() == people(&item).len()) { return Err(old()); } }
        save(app, f, &parts)?;
    }
    if !inn.is_empty() {
        let (there, mut set) = (Value::Object(was.item), Map::new());
        for k in inn.iter().filter(|k| !empty(&said(&there, k))) {
            match *k {
                // the parts a file cannot say stay as they are here
                "autori" => { set.insert("autori".into(), json!(there["autori"].as_array().into_iter().flatten().cloned().chain(item["autori"].as_array().into_iter().flatten().filter(|a| !PARTS.iter().any(|p| a["ruolo"] == p.0)).map(|a| json!({ "id": a["id"], "ruolo": a["ruolo"] }))).collect::<Vec<_>>())); }
                "collana" => { set.insert("collana".into(), there["collana"].clone()); set.insert("numero_serie".into(), there["numero_serie"].clone()); }
                "isbn" => { let (a, z) = isbn::variants(&thirteen(&there)); set.insert("isbn13".into(), json!(z)); set.insert("isbn10".into(), json!(a)); }
                "copertina" => {}
                k => { set.insert(k.into(), there[k].clone()); }
            }
        }
        if !set.is_empty() { routes::tx(app, |c| catalog::save(c, Some(book), &Value::Object(set)))?; }
        if inn.contains(&"copertina") { if let Some(i) = &was.cover { routes::set_cover(app, book, i)?; } }
    }
    let f = digital::one(&app.db(), f["id"].as_i64().unwrap_or(0))?;
    compare(app, &f)
}
/// The description of the item in a file of its own, as Calibre leaves it beside a book.
pub fn beside(app: &App, f: &Value) -> Res<Reply> {
    let b = catalog::get(&app.db(), f["libro_id"].as_i64().unwrap_or(0))?;
    let mut opf = markup::parse("<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"2.0\" unique-identifier=\"pinakes\"><metadata/></package>", false);
    put(&mut opf, &b, &FIELDS)?;
    let name = digital::nice(f);
    Ok(Reply::File { name: format!("{}.opf", name.rsplit_once('.').map_or(name.as_str(), |n| n.0)), mime: "application/oebps-package+xml".into(), bytes: written(&opf) })
}
