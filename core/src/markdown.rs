//! The library as a folder of Markdown files, one for each item, for Obsidian and the like. Written again, a file keeps
//! what was added to it by hand: of the header the program has its own keys, of the text what stands between two marks.
//! The keys are in `docs/markdown.md`.
use crate::{catalog, db, exchange, pictures, text, words::Words, App, Error, Req, Res};
use rusqlite::{types::Value as Sql, Connection};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub const FOLDER: &str = "cartella_note";
const BEGIN: &str = "<!-- pinakes:inizio";
const END: &str = "<!-- pinakes:fine -->";
/// A file larger than this was not written here.
const LONG: u64 = 8 * 1024 * 1024;
const KEYS: [&str; 30] = ["pinakes", "titolo", "sottotitolo", "autori", "traduttori", "illustratori", "curatori", "coloristi", "editori", "anno", "tipo", "isbn", "ean", "lingua", "pagine", "genere", "collane", "raccolte", "posizione", "copie",
    "parole_chiave", "stato", "voto", "iniziato", "finito", "preferito", "desiderio", "aggiunto", "copertina", "durata"];

/// The folder is one the person chose: it has to be there, and not to be that of the library.
pub fn good_folder(app: &App, p: &str) -> bool {
    let (Ok(p), true) = (crate::digital::real(Path::new(p)), Path::new(p).is_absolute()) else { return false };
    p.is_dir() && crate::digital::real(&app.dir).is_ok_and(|d| !p.starts_with(d))
}

/// A name every system takes, Windows with its rules too, and that a link between two notes can hold.
pub fn safe(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*#^[]`".contains(c) { ' ' } else { c }).collect();
    let mut out = String::new();
    for c in text::collapse(&s).chars() { if out.len() + c.len_utf8() > 150 { break; } out.push(c); }
    let out = out.trim_matches(['.', ' ']).to_string();
    let stem = out.split('.').next().unwrap_or("").trim().to_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&stem.as_str()) || (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.chars().count() == 4 && stem.ends_with(|c: char| c.is_numeric());
    if device { format!("_{out}") } else { out }
}

/// Header and text of a file that has a header.
fn split(s: &str) -> Option<(&str, &str)> {
    let start = s.strip_prefix("---\n").or_else(|| s.strip_prefix("---\r\n"))?;
    let mut at = 0;
    for l in start.split_inclusive('\n') {
        if l.trim_end() == "---" { return Some((&start[..at], &start[at + l.len()..])); }
        at += l.len();
    }
    None
}
fn key(l: &str) -> Option<&str> { let (k, _) = l.split_once(':')?; Some(k.trim_end()).filter(|k| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')) }
fn mark(s: &str) -> Option<String> { split(s)?.0.lines().find(|l| key(l) == Some("pinakes")).and_then(|l| l.split_once(':')).map(|(_, v)| v.trim().trim_matches(['"', '\'']).to_string()) }

/// What of a header was not written by the program, line by line.
fn theirs(head: &str) -> Vec<&str> {
    let mut mine = false;
    head.lines().filter(|l| {
        // what is indented, or an item of a list, belongs to the key above
        if !(l.starts_with([' ', '\t', '-']) || l.trim().is_empty()) { mine = key(l).is_some_and(|k| KEYS.contains(&k)); }
        !mine
    }).collect()
}

/// The files already here with the mark of an item, also where they were moved to. A link is not followed.
fn there(dir: &Path, deep: usize, files: &mut HashMap<String, PathBuf>, names: &mut HashSet<PathBuf>) -> Res<()> {
    let mut all: Vec<_> = std::fs::read_dir(dir)?.flatten().collect();
    all.sort_by_key(|f| f.file_name());
    for f in all {
        let (p, n) = (f.path(), f.file_name().to_string_lossy().into_owned());
        names.insert(dir.join(text::fold(&n)));
        let Ok(t) = f.file_type() else { continue };
        if t.is_dir() && deep > 0 && !n.starts_with('.') { let _ = there(&p, deep - 1, files, names); }
        if !t.is_file() || !n.to_lowercase().ends_with(".md") || f.metadata().map_or(true, |m| m.len() > LONG) { continue; }
        if let Some(m) = std::fs::read_to_string(&p).ok().and_then(|s| mark(s.trim_start_matches('\u{feff}'))) { files.entry(m).or_insert(p); }
    }
    Ok(())
}

/// The words of the interface as they go in a note: a language can come from a file, and one line of it closes no comment and opens no tag.
struct Said<'a>(&'a Words);
impl Said<'_> {
    fn say(&self, it: &str) -> String { text::collapse(&self.0.say(it)).replace(['<', '>'], "").replace("--", "–") }
    fn day(&self, d: &str) -> String { self.0.day(d) }
}

struct Note { mark: String, name: String, head: Vec<String>, body: String, cover: Option<String>, id: i64 }

fn note(c: &Connection, id: i64, w: &Words) -> Res<Note> {
    let b = catalog::get(c, id)?;
    let s = |k: &str| b[k].as_str().map(text::trim).filter(|s| !s.is_empty()).map(String::from);
    let names = |k: &str| b[k].as_array().into_iter().flatten().filter_map(|x| x["nome"].as_str().map(String::from)).collect::<Vec<_>>();
    let of = |r: &[&str]| b["autori"].as_array().into_iter().flatten().filter(|a| r.iter().any(|r| a["ruolo"] == *r)).filter_map(|a| a["nome"].as_str().map(String::from)).collect::<Vec<_>>();
    let made: String = c.query_row("SELECT created_at FROM libri WHERE id = ?", [id], |r| r.get(0))?;
    // the number alone would be found again in another library
    let mark = format!("{id}-{}", made.chars().filter(char::is_ascii_digit).collect::<String>());
    let series: Vec<String> = s("collana").map(|n| (n, s("numero_serie"))).into_iter().chain(b["altre_collane"].as_array().into_iter().flatten().filter_map(|x| Some((x["nome"].as_str()?.to_string(), x["numero_serie"].as_str().map(String::from)))))
        .map(|(n, i)| match i { Some(i) => format!("{n}, {i}"), None => n }).collect();
    let cover = s("copertina").filter(|n| exchange::safe_name(n));
    let ext = cover.as_deref().and_then(|n| n.rsplit_once('.')).map_or("jpg", |x| x.1);
    let file = cover.as_ref().map(|_| format!("pinakes-{id}.{ext}"));
    let path = b["genere_percorso"].as_array().into_iter().flatten().filter_map(|g| g["nome"].as_str()).collect::<Vec<_>>().join(" › ");
    let yes = |k: &str| (b[k] == 1).then_some(json!(true)).unwrap_or_default();
    let values = json!({
        "pinakes": mark, "titolo": s("titolo"), "sottotitolo": s("sottotitolo"), "autori": of(&["principale", "co-autore"]), "traduttori": of(&["traduttore"]), "illustratori": of(&["illustratore"]), "curatori": of(&["curatore"]), "coloristi": of(&["colorista"]),
        "editori": names("editori"), "anno": b["anno_pubblicazione"], "tipo": b["tipo_media"], "isbn": s("isbn13").or(s("isbn10")), "ean": s("ean"), "lingua": s("lingua"), "pagine": b["numero_pagine"], "genere": path, "collane": series, "raccolte": names("raccolte"),
        "posizione": s("posizione"), "copie": if b["is_desiderata"] == 1 { Value::Null } else { b["copie_totali"].clone() }, "parole_chiave": s("parole_chiave").map(|p| p.split([',', ';']).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect::<Vec<_>>()),
        "stato": b["stato_lettura"], "voto": b["rating"], "iniziato": s("date_started"), "finito": s("date_read"), "preferito": yes("preferito"), "desiderio": yes("is_desiderata"), "aggiunto": made.get(..10), "copertina": file, "durata": b["durata_minuti"],
    });
    // what JSON writes on one line is good YAML too
    let head = KEYS.iter().filter_map(|k| { let v = &values[*k]; (!v.is_null() && v != "" && v.as_array().is_none_or(|a| !a.is_empty())).then(|| format!("{k}: {v}")) }).collect();
    // no text can close the part of the program, nor bring a tag with it
    let clean = |t: &str| t.replace("\r\n", "\n").replace('<', "&lt;").trim().to_string();
    let w = Said(w);
    let quote = |t: &str| clean(t).lines().map(|l| format!("> {l}")).collect::<Vec<_>>().join("\n");
    let mut out: Vec<String> = vec![];
    if let Some(f) = &file { out.push(format!("![]({f})")); }
    out.push(format!("# {}", clean(&text::collapse(b["titolo"].as_str().unwrap_or("")))));
    if let Some(t) = s("sottotitolo") { out.push(format!("*{}*", clean(&text::collapse(&t)))); }
    if let Some(t) = s("descrizione") { out.push(clean(&t)); }
    if let Some(t) = s("tracce") { out.push(format!("## {}\n\n{}", w.say("Tracce"), clean(&t).lines().map(|l| format!("- {l}")).collect::<Vec<_>>().join("\n"))); }
    if let Some(t) = s("review") { out.push(format!("## {}\n\n{}", w.say("Recensione"), clean(&t))); }
    if let Some(t) = s("private_comment") { out.push(format!("## {}\n\n{}", w.say("Commento privato"), clean(&t))); }
    let rows = |sql: &str| catalog::rows(c, sql, &[Sql::Integer(id)]);
    let read: Vec<String> = rows("SELECT * FROM letture WHERE libro_id = ? ORDER BY coalesce(inizio, fine), id")?.iter().map(|x| {
        let days: Vec<String> = ["inizio", "fine"].iter().filter_map(|k| x[*k].as_str().map(|d| w.day(d))).collect();
        let more = [x["voto"].as_f64().map(|v| format!("{v}/5")), (x["abbandonata"] == 1).then(|| w.say("Abbandonato")), x["nota"].as_str().map(|n| clean(&text::collapse(n)))];
        format!("- {}", std::iter::once(days.join(" – ")).chain(more.into_iter().flatten()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "))
    }).collect();
    if !read.is_empty() { out.push(format!("## {}\n\n{}", w.say("Letture"), read.join("\n"))); }
    let notes = rows("SELECT * FROM appunti WHERE libro_id = ? ORDER BY quando, id")?;
    for (kind, title) in [(1, w.say("Citazioni")), (0, w.say("Note"))] {
        let some: Vec<String> = notes.iter().filter(|n| n["citazione"] == kind).map(|n| {
            let t = n["testo"].as_str().unwrap_or("");
            let at = [n["pagina"].as_str().map(|p| w.say("pagina {n}").replace("{n}", &clean(p))), n["quando"].as_str().map(|d| w.day(d))].into_iter().flatten().collect::<Vec<_>>().join(", ");
            format!("{}\n\n— {at}", if kind == 1 { quote(t) } else { clean(t) })
        }).collect();
        if !some.is_empty() { out.push(format!("## {title}\n\n{}", some.join("\n\n"))); }
    }
    let who = of(&["principale"]);
    let name = safe(&[b["titolo"].as_str().unwrap_or(""), who.first().map_or("", String::as_str)].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" - "));
    Ok(Note { mark, name: if name.is_empty() { format!("{} {id}", w.0.file("Libro")) } else { name }, head, body: out.join("\n\n"), cover, id })
}

/// Written beside and put in its place whole; a file that says the same is left alone, so that nothing is synchronised again.
fn write(to: &Path, b: &[u8]) -> Res<bool> {
    if std::fs::read(to).is_ok_and(|old| old == b) { return Ok(false); }
    let tmp = to.with_file_name(format!(".pinakes-{}.tmp", std::process::id()));
    let done = crate::anew(&tmp).and_then(|mut f| std::io::Write::write_all(&mut f, b)).and_then(|_| std::fs::rename(&tmp, to));
    if done.is_err() { let _ = std::fs::remove_file(&tmp); }
    Ok(done.map(|_| true)?)
}

pub fn export(app: &App, b: &Value) -> Res<Value> {
    let _one = app.files();
    let dir = b["cartella"].as_str().unwrap_or("").trim().to_string();
    if !good_folder(app, &dir) { return Err(Error::new(422, "Scegli una cartella che esiste, fuori da quella dei dati.").with(json!({ "field": "cartella" }))); }
    let dir = crate::digital::real(Path::new(&dir))?;
    let (notes, say) = {
        let c = app.db();
        let mut q = Req::new("GET", "/api/books", vec![]);
        if let Some(ids) = b["ids"].as_array() { q.query.insert("ids".into(), ids.iter().filter_map(Value::as_i64).map(|i| i.to_string()).collect::<Vec<_>>().join(",")); }
        let w = Words::of(&c)?;
        let mut notes = vec![];
        for i in catalog::list(&c, &q, true)?["items"].as_array().into_iter().flatten().filter(|i| i["is_desiderata"] != 1 || b["con_desiderata"] == true) { notes.push(note(&c, i["id"].as_i64().unwrap_or(0), &w)?); }
        db::set_setting(&c, FOLDER, &dir.display().to_string())?;
        (notes, Said(&w).say("Questa parte la riscrive Pinakes: quello che aggiungi fuori dai due segni resta."))
    };
    let (mut files, mut names) = Default::default();
    there(&dir, 8, &mut files, &mut names)?;
    let (mut new, mut changed, mut same, mut unmarked) = (0, 0, 0, 0);
    for n in notes {
        let old = files.get(&n.mark).map(|p| Ok::<_, Error>((p.clone(), std::fs::read_to_string(p)?))).transpose()?;
        let (to, all) = match &old {
            Some((p, s)) => {
                let s = s.trim_start_matches('\u{feff}');
                let (head, body) = split(s).unwrap_or(("", s));
                let nl = if s.contains("\r\n") { "\r\n" } else { "\n" };
                let head: Vec<&str> = n.head.iter().map(String::as_str).chain(theirs(head)).collect();
                // whoever took the marks away wants the text to be left alone
                let part = body.find(BEGIN).and_then(|i| Some((i, i + body[i..].find("-->")? + 3))).and_then(|(i, j)| Some((i, j, j + body[j..].find(END)?)));
                let body = match part {
                    Some((_, j, k)) => format!("{}{nl}{nl}{}{nl}{nl}{}", &body[..j], n.body.replace('\n', nl), &body[k..]),
                    None => { unmarked += 1; body.to_string() }
                };
                (p.clone(), format!("---{nl}{}{nl}---{nl}{body}", head.join(nl)))
            }
            None => {
                let mut name = format!("{}.md", n.name);
                let mut i = 1;
                while !names.insert(dir.join(text::fold(&name))) { i += 1; name = if i == 2 { format!("{} ({}).md", n.name, n.id) } else { format!("{} ({}-{i}).md", n.name, n.id) }; }
                (dir.join(name), format!("---\n{}\n---\n{BEGIN} · {say} -->\n\n{}\n\n{END}\n", n.head.join("\n"), n.body))
            }
        };
        // whatever the name is made of, a note is written in the folder chosen and nowhere else
        if !(if old.is_some() { to.starts_with(&dir) } else { to.parent() == Some(dir.as_path()) }) { return Err(Error::new(422, "Nome del file non valido.")); }
        match (write(&to, all.as_bytes())?, old.is_some()) { (true, false) => new += 1, (true, true) => changed += 1, _ => same += 1 }
        // the cover has the number of the item in its name: nobody else calls a picture like this
        let cover = n.cover.as_ref().and_then(|c| Some((std::fs::read(app.dir.join("copertine").join(c)).ok()?, c.rsplit_once('.')?.1.to_string())));
        for ext in pictures::KINDS {
            let p = to.with_file_name(format!("pinakes-{}.{ext}", n.id));
            match &cover {
                Some((b, e)) if e == ext => { write(&p, b)?; }
                _ => if std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_file()) { std::fs::remove_file(&p)?; }
            }
        }
    }
    Ok(json!({ "nuovi": new, "aggiornati": changed, "uguali": same, "senza_segni": unmarked, "cartella": dir.display().to_string() }))
}
