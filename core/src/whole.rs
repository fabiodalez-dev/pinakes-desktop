//! The whole library as one JSON file, there and back. Which tables and columns there are is read from the library
//! itself, so that what is added to it tomorrow is in the file by itself: see `docs/json.md`.
use crate::{attachments, people, archives, catalog, copies, db, exchange, exemplars, readers, scrape, App, Error, Reply, Res};
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{params, params_from_iter, types::Value as Sql, Connection, OptionalExtension};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;

/// The tables that do not go in the file, each with the reason. A new table is in the file unless it is written here.
pub const LEFT_OUT: &[(&str, &str)] = &[("digitali", "books and recordings weigh too much for one JSON file, and a row without its file is of no use: they go in the backup"),
    ("seguiti", "what was seen in the folders of this computer: it is seen again wherever they are"),
    ("invii", "where those files were sent: it says something only beside them"),
    ("consegne", "what the readers of this house were given: the readers are of this computer"),
    ("notizie_numeri", "news to read and throw away: their files are in no copy"),
    ("notizie_viste", "which articles were already taken: a feed tells them again"),
    ("digitali_lettori", "where each one got to in those files"),
    ("segni", "places inside those files: the words highlighted and the notes are in the diary, which is here"),
    ("avvisi", "what this computer already said and what was set aside on it: the notices are worked out again from the rest")];
/// What is worked out again from the rest: (table, column), `*` for any table.
pub const DERIVED: &[(&str, &str)] = &[("*", "cerca"), ("*", "cerca_fold"), ("libri", "ordine_autore"), ("libri", "ordine_titolo"), ("libri", "opera"), ("autori", "chiave"), ("persone", "chiave"),
    ("posizioni", "percorso"), ("posizioni", "stanza"), ("posizioni", "scaffale"), ("posizioni", "mensola")];
const NAME: &str = "pinakes-desktop";
const FORMAT: i64 = 1;
/// The pictures that fit in a file that is read all at once; more than this is what the backup is for.
const PICTURES: u64 = 300 * 1024 * 1024;
const LARGEST: usize = 600 * 1024 * 1024;

fn derived(t: &str, col: &str) -> bool { DERIVED.iter().any(|(a, b)| (*a == "*" || *a == t) && *b == col) }

struct Ref { col: String, to: String, owned: bool }
struct Table { name: String, cols: Vec<String>, id: bool, refs: Vec<Ref>, unique: Vec<Vec<String>> }

/// The tables of a library, those the others point to first.
fn tables(c: &Connection) -> Res<Vec<Table>> {
    let texts = |sql: &str, t: &str| -> Res<Vec<String>> { Ok(c.prepare(sql)?.query_map([t], |r| r.get(0))?.collect::<Result<_, _>>()?) };
    let mut left = vec![];
    for name in texts("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name <> ? ORDER BY rowid", "")? {
        if LEFT_OUT.iter().any(|x| x.0 == name) { continue; }
        let cols = texts("SELECT name FROM pragma_table_info(?)", &name)?;
        let refs: Vec<Ref> = c.prepare("SELECT f.\"from\", f.\"table\", f.on_delete = 'CASCADE' FROM pragma_foreign_key_list(?1) f JOIN pragma_table_info(?1) t ON t.name = f.\"from\" ORDER BY t.cid")?
            .query_map([&name], |r| Ok(Ref { col: r.get(0)?, to: r.get(1)?, owned: r.get(2)? }))?.collect::<Result<_, _>>()?;
        let mut unique = vec![];
        for i in texts("SELECT name FROM pragma_index_list(?) WHERE \"unique\" AND NOT partial AND origin <> 'pk'", &name)? {
            let of: Vec<Option<String>> = c.prepare("SELECT name FROM pragma_index_info(?) ORDER BY seqno")?.query_map([i], |r| r.get(0))?.collect::<Result<_, _>>()?;
            // one made of an expression has no column to look at
            if let Some(of) = of.into_iter().collect::<Option<Vec<_>>>() { unique.push(of); }
        }
        left.push(Table { id: cols.iter().any(|x| x == "id"), name, cols, refs, unique });
    }
    let mut out: Vec<Table> = vec![];
    while !left.is_empty() {
        let ready = left.iter().position(|t| t.refs.iter().all(|r| r.to == t.name || out.iter().any(|o| o.name == r.to))).unwrap_or(0);
        out.push(left.remove(ready));
    }
    Ok(out)
}

// ---- out ---------------------------------------------------------------------

pub fn export(app: &App, pictures: bool) -> Res<Reply> {
    let _all = readers::As::new(readers::ALL);
    let c = app.db();
    let mut out = vec![];
    let head = json!({ "formato": NAME, "versione": FORMAT, "schema": db::VERSION, "programma": env!("CARGO_PKG_VERSION"), "quando": catalog::today() });
    let head = head.to_string();
    write!(out, "{},\n\"tabelle\": {{", &head[..head.len() - 1])?;
    for (i, t) in tables(&c)?.iter().enumerate() {
        write!(out, "{}\n{}: [", if i > 0 { "," } else { "" }, json!(t.name))?;
        let cols: Vec<String> = t.cols.iter().filter(|x| !derived(&t.name, x)).map(|x| format!("\"{x}\"")).collect();
        let only = if t.name == "impostazioni" { format!("WHERE NOT {}", exchange::of_here()) } else { String::new() };
        for (i, r) in catalog::rows(&c, &format!("SELECT {} FROM \"{}\" {only}", cols.join(", "), t.name), &[])?.iter().enumerate() { write!(out, "{}\n{r}", if i > 0 { "," } else { "" })?; }
        write!(out, "]")?;
    }
    write!(out, "}},\n\"numeri\": {}", Value::Object(catalog::rows(&c, "SELECT name, seq FROM sqlite_sequence", &[])?.into_iter().map(|x| (x["name"].as_str().unwrap_or("").to_string(), x["seq"].clone())).collect()))?;
    if pictures {
        write!(out, ",\n\"immagini\": {{")?;
        let mut names: Vec<String> = copies::covers_of(&c)?.into_iter().filter(|n| is_name(n)).collect();
        names.sort();
        let (mut left, mut first) = (PICTURES, true);
        for n in names {
            let Ok(b) = std::fs::read(app.dir.join("copertine").join(&n)) else { continue };
            left = left.checked_sub(b.len() as u64).ok_or_else(|| Error::new(413, "Le immagini sono troppe per un file solo: esporta senza, oppure salva una copia di sicurezza."))?;
            write!(out, "{}\n{}: \"{}\"", if first { "" } else { "," }, json!(n), STANDARD.encode(b))?;
            first = false;
        }
        write!(out, "}}")?;
    }
    out.extend(b"}\n");
    Ok(Reply::File { name: format!("pinakes-{}.json", catalog::today()), mime: "application/json".into(), bytes: out })
}

fn is_name(n: &str) -> bool { exchange::safe_name(n) || archives::is_file(n) || attachments::is_file(n) || crate::emeroteca::is_file(n) }

// ---- in ----------------------------------------------------------------------

fn odd() -> Error { Error::new(422, "Il file non è un’esportazione JSON di Pinakes Desktop.") }

/// Reads the file into a library of its own, where every rule of the tables holds; gives also the names it did not know.
fn read(v: &Value) -> Res<(Connection, Vec<String>)> {
    let all = v["tabelle"].as_object().filter(|_| v["formato"] == NAME).ok_or_else(odd)?;
    if v["versione"].as_i64().unwrap_or(1) > FORMAT || v["schema"].as_i64().unwrap_or(1) > db::VERSION { return Err(Error::new(409, "Questo file è stato fatto con una versione più recente di Pinakes Desktop. Aggiorna il programma.")); }
    let c = db::blank()?;
    c.execute_batch("PRAGMA foreign_keys = OFF; BEGIN")?;
    let known = tables(&c)?;
    let mut strange: Vec<String> = all.keys().filter(|k| !known.iter().any(|t| t.name == **k)).cloned().collect();
    for t in &known {
        let Some(rows) = all.get(&t.name) else { continue };
        c.execute(&format!("DELETE FROM \"{}\"", t.name), [])?;
        for (n, row) in rows.as_array().ok_or_else(odd)?.iter().enumerate() {
            let bad = |why: String| Error::new(422, "Il file contiene un dato che la biblioteca non accetta.").with(json!({ "tabella": t.name, "riga": n + 1, "detail": why }));
            let (mut cols, mut vals) = (vec![], vec![]);
            for (k, x) in row.as_object().ok_or_else(odd)? {
                if derived(&t.name, k) { continue; }
                if !t.cols.contains(k) { let k = format!("{}.{k}", t.name); if !strange.contains(&k) && strange.len() < 100 { strange.push(k); } continue; }
                cols.push(format!("\"{k}\""));
                vals.push(match x {
                    Value::Null => Sql::Null,
                    Value::Bool(b) => Sql::Integer(*b as i64),
                    Value::Number(n) => n.as_i64().map(Sql::Integer).or(n.as_f64().map(Sql::Real)).unwrap_or(Sql::Null),
                    Value::String(s) => Sql::Text(s.clone()),
                    _ => return Err(bad(k.clone())),
                });
            }
            if t.name == "autori" { cols.push("chiave".into()); vals.push(Sql::Text(catalog::author_key(row["nome"].as_str().unwrap_or("")))); }
            if t.name == "persone" { cols.push("chiave".into()); vals.push(Sql::Text(people::key(row["nome"].as_str().unwrap_or("")))); }
            if cols.is_empty() { continue; }
            c.prepare_cached(&format!("INSERT INTO \"{}\" ({}) VALUES ({})", t.name, cols.join(", "), vec!["?"; cols.len()].join(", ")))?.execute(params_from_iter(vals)).map_err(|e| bad(e.to_string()))?;
        }
    }
    if let Some(t) = c.query_row("SELECT \"table\" FROM pragma_foreign_key_check LIMIT 1", [], |r| r.get::<_, String>(0)).optional()? {
        return Err(Error::new(422, "Il file contiene un dato che la biblioteca non accetta.").with(json!({ "tabella": t, "detail": "foreign key" })));
    }
    c.execute(&format!("DELETE FROM impostazioni WHERE {}", exchange::of_here()), [])?;
    readers::by_code(&c)?;
    // a number once used is not given to another item
    for (t, n) in v["numeri"].as_object().into_iter().flatten() { c.execute("UPDATE sqlite_sequence SET seq = max(seq, ?) WHERE name = ?", params![n.as_i64().unwrap_or(0).clamp(0, 1 << 52), t])?; }
    // whoever writes the file by hand may say how many copies there are and nothing else
    for x in catalog::rows(&c, "SELECT id, copie_totali FROM libri l WHERE is_desiderata = 0 AND copie_totali > 0 AND NOT EXISTS (SELECT 1 FROM copie WHERE libro_id = l.id)", &[])? { exemplars::fit(&c, x["id"].as_i64().unwrap_or(0), x["copie_totali"].as_i64().unwrap_or(1))?; }
    exchange::tidy_up(&c)?;
    // nor who had something: the name on the loan is enough
    people::convert(&c)?;
    let ids = |t: &str| -> Res<Vec<i64>> { Ok(c.prepare(&format!("SELECT id FROM {t}"))?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?) };
    for i in ids("libri")? { catalog::reindex(&c, i)?; }
    crate::emeroteca::index_all(&c)?;
    for k in ["units", "agents", "activities", "places"] { let k = archives::kind(k)?; for i in ids(k.table)? { archives::index(&c, k, i)?; } }
    c.execute_batch("COMMIT; PRAGMA foreign_keys = ON")?;
    Ok((c, strange))
}

/// Where the pictures of the file are: in the file itself, or already in the folder of this library.
struct Pictures<'a> { app: &'a App, inside: Option<&'a Map<String, Value>>, wrote: Vec<std::path::PathBuf> }
impl Pictures<'_> {
    fn bytes(&self, n: &str) -> Option<Vec<u8>> {
        let s = self.inside?.get(n)?.as_str()?;
        let most = if archives::is_file(n) || attachments::is_file(n) || crate::emeroteca::is_file(n) { archives::LARGEST } else { exchange::COVER as usize };
        let b = STANDARD.decode(s).ok().filter(|b| b.len() <= most)?;
        (attachments::is_file(n) || crate::emeroteca::is_file(n) && b.starts_with(b"%PDF-") || scrape::image_kind(&b).is_some() || archives::is_file(n) && archives::file_kind(&b).is_some()).then_some(b)
    }
    fn at(&self, n: &str) -> std::path::PathBuf { self.app.dir.join("copertine").join(n) }
    fn is(&self, n: &str) -> bool { is_name(n) && (self.at(n).is_file() || self.bytes(n).is_some()) }
    /// Puts the picture in the folder with the name it has from now on; one already there is the same.
    fn put(&mut self, from: &str, to: &str) -> Res<()> {
        let p = self.at(to);
        if p.exists() { return Ok(()); }
        let b = match self.bytes(from) { Some(b) => b, None => std::fs::read(self.at(from))? };
        self.wrote.push(p.clone());
        Ok(std::fs::write(p, b)?)
    }
}

/// Takes in a file. In an empty library it comes back as it was; in one with something in it, what is new is added and
/// what is there stays as it is. Without `run` nothing changes, and the answer says what would.
pub fn import(app: &App, bytes: &[u8], run: bool) -> Res<Value> {
    let _all = readers::As::new(readers::ALL);
    let _one = app.files();
    if bytes.len() > LARGEST { return Err(Error::new(413, "Il file è troppo grande.")); }
    let v: Value = serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)).map_err(|_| odd())?;
    let (src, strange) = read(&v)?;
    let mut pics = Pictures { app, inside: v["immagini"].as_object(), wrote: vec![] };
    let mut lost = 0;
    for (t, col) in copies::PICTURES {
        for x in catalog::rows(&src, &format!("SELECT id, {col} AS n FROM {t} WHERE {col} IS NOT NULL"), &[])? {
            if pics.is(x["n"].as_str().unwrap_or("")) { continue; }
            lost += 1;
            let id = x["id"].as_i64();
            // a row that is nothing but its picture goes with it
            if src.execute(&format!("UPDATE {t} SET {col} = NULL WHERE id = ?"), [id]).is_err() { src.execute(&format!("DELETE FROM {t} WHERE id = ?"), [id])?; }
        }
    }
    let count = |c: &Connection, sql: &str| -> Res<i64> { Ok(c.query_row(sql, [], |r| r.get(0))?) };
    let empty = count(&app.db(), "SELECT (SELECT count(*) FROM libri) + (SELECT count(*) FROM autori) + (SELECT count(*) FROM raccolte) + (SELECT count(*) FROM posizioni) + (SELECT count(*) FROM archivio_unita) + (SELECT count(*) FROM archivio_soggetti) + (SELECT count(*) FROM emeroteca_testate) + (SELECT count(*) FROM emeroteca_articoli) + (SELECT count(*) FROM presi)")? == 0;
    let done = if empty { fill(app, &src, &mut pics, run) } else { join(app, &src, &mut pics, run) };
    if done.is_err() { pics.wrote.iter().for_each(|f| { let _ = std::fs::remove_file(f); }); }
    let mut r = done?;
    r["vuota"] = json!(empty); r["senza_immagine"] = json!(lost); r["ignorati"] = json!(strange);
    Ok(r)
}

fn fill(app: &App, src: &Connection, pics: &mut Pictures, run: bool) -> Res<Value> {
    let mut new = Map::new();
    for t in tables(src)? { new.insert(t.name.clone(), json!(src.query_row(&format!("SELECT count(*) FROM \"{}\"", t.name), [], |r| r.get::<_, i64>(0))?)); }
    if run {
        for n in copies::covers_of(src)? { pics.put(&n, &n)?; }
        let mine = catalog::rows(&app.db(), &format!("SELECT chiave, valore FROM impostazioni WHERE NOT {}", exchange::of_here()), &[])?;
        exchange::replace(app, src)?;
        // what the file does not say stays as it was chosen here
        for x in mine { app.db().execute("INSERT OR IGNORE INTO impostazioni (chiave, valore) VALUES (?, ?)", params![x["chiave"].as_str(), x["valore"].as_str()])?; }
        readers::orphans(&app.db())?;
    }
    Ok(json!({ "aggiunti": new, "gia": 0, "errori": [] }))
}

type Row = Map<String, Value>;
fn sql(v: &Value) -> Sql {
    match v { Value::Null => Sql::Null, Value::String(s) => Sql::Text(s.clone()), Value::Number(n) => n.as_i64().map(Sql::Integer).or(n.as_f64().map(Sql::Real)).unwrap_or(Sql::Null), _ => Sql::Null }
}

/// The same thing already here before this file, if there is one.
fn twin(c: &Connection, src: &Connection, t: &Table, row: &Row, old: i64, fresh: &HashSet<i64>) -> Res<Option<i64>> {
    let first = |sql: &str, p: Vec<Sql>| -> Res<Option<i64>> { Ok(c.prepare_cached(sql)?.query_map(params_from_iter(p), |r| r.get::<_, i64>(0))?.collect::<Result<Vec<_>, _>>()?.into_iter().find(|i| !fresh.contains(i))) };
    match t.name.as_str() {
        "libri" => {
            let b = catalog::get_any(src, old)?;
            let authors = b["autori"].as_array().into_iter().flatten().filter(|a| a["ruolo"] == "principale").filter_map(|a| a["nome"].as_str().map(String::from)).collect();
            Ok(exchange::find(c, &exchange::Row { book: b.as_object().cloned().unwrap_or_default(), authors, ..Default::default() })?.filter(|i| !fresh.contains(i)))
        }
        "autori" => first("SELECT id FROM autori WHERE chiave = ? AND lower(nome) = lower(?)", vec![sql(&row["chiave"]), sql(&row["nome"])]),
        "posizioni" => first("SELECT id FROM posizioni WHERE parent_id IS ? AND tipo = ? AND nome = ?", vec![sql(&row["parent_id"]), sql(&row["tipo"]), sql(&row["nome"])]),
        // a magazine is the same by its ISSN, or by its title when one of the two does not have it
        "emeroteca_testate" => first("SELECT id FROM emeroteca_testate WHERE issn = ?1 OR ((issn IS NULL OR ?1 IS NULL) AND lower(titolo) = lower(?2)) ORDER BY issn IS NULL", vec![sql(&row["issn"]), sql(&row["titolo"])]),
        "emeroteca_articoli" => first("SELECT id FROM emeroteca_articoli WHERE lower(titolo) = lower(?) AND testata_id IS ? AND anno IS ? AND numero IS ? AND pagine IS ?", ["titolo", "testata_id", "anno", "numero", "pagine"].iter().map(|k| sql(&row[*k])).collect()),
        "generi" => first("SELECT id FROM generi WHERE parent_id IS ? AND nome = ? COLLATE NOCASE", vec![sql(&row["parent_id"]), sql(&row["nome"])]),
        _ => {
            for u in t.unique.iter().filter(|u| u.iter().all(|k| !row[k].is_null())) {
                if let Some(i) = first(&format!("SELECT id FROM \"{}\" WHERE {}", t.name, u.iter().map(|k| format!("\"{k}\" = ?")).collect::<Vec<_>>().join(" AND ")), u.iter().map(|k| sql(&row[k])).collect())? { return Ok(Some(i)); }
            }
            if !t.unique.is_empty() { return Ok(None); }
            let same: Vec<&String> = t.cols.iter().filter(|k| *k != "id" && !derived(&t.name, k)).collect();
            first(&format!("SELECT id FROM \"{}\" WHERE {}", t.name, same.iter().map(|k| format!("\"{k}\" IS ?")).collect::<Vec<_>>().join(" AND ")), same.iter().map(|k| sql(&row[*k])).collect())
        }
    }
}

/// Adds what is not there yet. Everything gets a number of this library, and whoever pointed to it follows.
fn join(app: &App, src: &Connection, pics: &mut Pictures, run: bool) -> Res<Value> {
    let c = app.db();
    if run { copies::make(app, &c, "importazione")?; }
    let tx = c.unchecked_transaction()?;
    let (mut new, mut here, mut wrong): (BTreeMap<String, i64>, i64, Vec<Value>) = Default::default();
    // for each table the number there, the number here, and whether it has just come in
    let mut map: HashMap<String, HashMap<i64, (i64, bool)>> = HashMap::new();
    for t in tables(src)?.iter().filter(|t| t.name != "impostazioni") {
        let mut fresh = HashSet::new();
        // the bin stays where it is
        let only = if t.cols.iter().any(|x| x == "deleted_at") { "WHERE deleted_at IS NULL" } else { "" };
        let mut wait: Vec<Value> = catalog::rows(src, &format!("SELECT * FROM \"{}\" {only}", t.name), &[])?;
        let up: Vec<&str> = t.refs.iter().filter(|r| r.to == t.name).map(|r| r.col.as_str()).collect();
        while !wait.is_empty() {
            // what stands inside another one comes after it
            let known = |r: &Value| up.iter().all(|k| r[*k].as_i64().is_none_or(|p| map.get(&t.name).is_some_and(|m| m.contains_key(&p))));
            let (mut now, later): (Vec<_>, Vec<_>) = wait.into_iter().partition(known);
            if now.is_empty() { now = later; wait = vec![]; } else { wait = later; }
            for r in now {
                let mut row = r.as_object().cloned().unwrap_or_default();
                let old = row.get("id").and_then(Value::as_i64).unwrap_or(0);
                let mut owners: Vec<(&str, i64, bool)> = vec![];
                let mut lost = false;
                for f in &t.refs {
                    let Some(there) = row[&f.col].as_i64() else { continue };
                    match map.get(&f.to).and_then(|m| m.get(&there)) {
                        Some((i, new)) => { row[&f.col] = json!(i); if f.owned && f.to != t.name { owners.push((&f.to, there, *new)); } }
                        None => { row[&f.col] = Value::Null; lost |= f.owned && f.to != t.name; }
                    }
                }
                // these point by a word and a number, which the tables do not know of
                if t.name == "archivio_relazioni" {
                    for end in ["da", "a"] {
                        let there = row[&format!("{end}_id")].as_i64().unwrap_or(0);
                        match map.get(&format!("archivio_{}", row[&format!("{end}_tipo")].as_str().unwrap_or(""))).and_then(|m| m.get(&there)) {
                            Some((i, new)) => { row[&format!("{end}_id")] = json!(i); owners.push(("", there, *new)); }
                            None => lost = true,
                        }
                    }
                    owners.sort_by_key(|o| !o.2);
                }
                if lost { continue; }
                if let Some(first) = owners.first() {
                    // it belongs to an item: it comes in with a new one, or to put an old one in something new
                    let on = match owners.iter().find(|o| o.0 == "libri") { Some(b) => b.2 || first.0 != "libri" && first.2, None => first.2 };
                    // but what a person must not see is kept from them also when all is already here
                    if !on && !t.name.starts_with("nascosti") { continue; }
                    // a code two things cannot share stays with the one that was here
                    for u in t.unique.iter().filter(|u| u.len() == 1) {
                        if !row[&u[0]].is_null() && tx.query_row(&format!("SELECT count(*) FROM \"{}\" WHERE \"{}\" = ?", t.name, u[0]), [sql(&row[&u[0]])], |r| r.get::<_, i64>(0))? > 0 { row[&u[0]] = Value::Null; }
                    }
                } else if t.id {
                    match twin(&tx, src, t, &row, old, &fresh) {
                        Ok(None) => {}
                        Ok(Some(i)) => {
                            // what one of the two keeps out of the public page stays out
                            for (of, k) in [("tag", "fuori_pagina"), ("libri", "non_pubblicare")] { if t.name == of && row[k] == 1 { tx.execute(&format!("UPDATE main.{of} SET {k} = 1 WHERE id = ?"), [i])?; } }
                            // nor does an age the file knows and this library does not
                            for (of, k) in [("lettori", "eta"), ("libri", "classificazione_eta")] { if t.name == of && !row[k].is_null() { tx.execute(&format!("UPDATE main.{of} SET {k} = coalesce({k}, ?) WHERE id = ?"), params![sql(&row[k]), i])?; } }
                            map.entry(t.name.clone()).or_default().insert(old, (i, false)); here += (t.name == "libri") as i64; continue; }
                        // its codes are those of two items
                        Err(e) if e.status == 409 => { wrong.push(json!({ "titolo": row["titolo"], "errore": e.msg })); continue; }
                        Err(e) => return Err(e),
                    }
                }
                let cols: Vec<&String> = t.cols.iter().filter(|k| *k != "id").collect();
                let n = tx.prepare_cached(&format!("INSERT OR IGNORE INTO \"{}\" ({}) VALUES ({})", t.name, cols.iter().map(|k| format!("\"{k}\"")).collect::<Vec<_>>().join(", "), vec!["?"; cols.len()].join(", ")))?.execute(params_from_iter(cols.iter().map(|k| sql(&row[*k]))))?;
                if n == 0 { if let Some(x) = row.get("titolo") { wrong.push(json!({ "titolo": x, "errore": "Esiste già un elemento con questo nome." })); } continue; }
                *new.entry(t.name.clone()).or_default() += 1;
                if !t.id { continue; }
                let id = tx.last_insert_rowid();
                fresh.insert(id);
                map.entry(t.name.clone()).or_default().insert(old, (id, true));
                for (_, col) in copies::PICTURES.iter().filter(|p| p.0 == t.name) {
                    let Some(n) = row[*col].as_str() else { continue };
                    // the name of a picture begins with the number of what it belongs to
                    let to = match re!(r"\A([a-z]{0,2})(\d+)(-.+)\z").captures(n) {
                        Some(m) => { let was = m[2].parse::<i64>().unwrap_or(0); let is = if was == old { Some(id) } else { owners.iter().find(|o| o.1 == was).and_then(|o| map.get(o.0)?.get(&was).map(|x| x.0)) }; is.map(|i| format!("{}{i}{}", &m[1], &m[3])) }
                        None => None,
                    }.unwrap_or_else(|| n.to_string());
                    if to != n { tx.execute(&format!("UPDATE \"{}\" SET \"{col}\" = ? WHERE id = ?", t.name), params![to, id])?; }
                    if run { pics.put(n, &to)?; }
                }
            }
        }
    }
    // the tags of an item that was here do not come in, but from whom they kept it, and off the page, it stays
    let on = |r: &Value| map.get("libri").and_then(|m| m.get(&r["libro_id"].as_i64()?)).filter(|x| !x.1).map(|x| x.0);
    for r in catalog::rows(src, "SELECT n.lettore_id, j.libro_id FROM main.nascosti_tag n JOIN main.libri_tag j ON j.tag_id = n.tag_id", &[])? {
        let Some((l, b)) = r["lettore_id"].as_i64().and_then(|l| map.get("lettori")?.get(&l)).zip(on(&r)) else { continue };
        readers::Held { from: vec![l.0], out: false }.stay(&tx, b)?;
    }
    for r in catalog::rows(src, "SELECT j.libro_id FROM main.libri_tag j JOIN main.tag t ON t.id = j.tag_id WHERE t.fuori_pagina = 1", &[])? {
        if let Some(b) = on(&r) { readers::Held { from: vec![], out: true }.stay(&tx, b)?; }
    }
    crate::places::mend(&tx)?;
    for (i, _) in map.get("libri").into_iter().flat_map(HashMap::values).filter(|x| x.1) { catalog::reindex(&tx, *i)?; }
    if new.keys().any(|k| k.starts_with("emeroteca")) { crate::emeroteca::index_all(&tx)?; }
    if run { tx.commit()?; }
    Ok(json!({ "aggiunti": new, "gia": here, "errori": wrong }))
}
