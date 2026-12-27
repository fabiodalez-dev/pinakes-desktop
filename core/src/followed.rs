//! Folders of books that belong to somebody else's order: they are read, and nothing in them is ever moved, renamed or written.
//! What is new in them is proposed, what has moved is found again, what is missing is said.
use crate::{catalog::rows, db, digital, ebook, App, Error, Req, Res};
use rusqlite::{params, types::Value as Sql, Connection};
use serde_json::{json, Value};
use std::{collections::HashMap, path::{Path, PathBuf}, time::{Duration, Instant, UNIX_EPOCH}};

pub const FOLDERS: &str = "cartelle_seguite";
const LAST: &str = "cartelle_lette";
const MOST: usize = 20;
/// Names looked at in all, and how deep: a whole disk is not a folder of books.
const NAMES: usize = 200_000;
const DEEP: usize = 20;
/// One request looks inside new files for this long at most, then the page asks again.
const TURN: Duration = Duration::from_secs(3);
const PAGE: usize = 20;
/// What stands in the place of the path of a file set aside in another library.
const SET_ASIDE: &str = "impronta:";

/// The files nobody has seen yet: not in the library, not set aside, neither here nor under another name.
const NEW: &str = "FROM seguiti s WHERE s.ignorato = 0 AND NOT EXISTS (SELECT 1 FROM digitali d WHERE d.impronta = s.impronta OR d.collegato = 1 AND d.posto = s.percorso OR d.originale = s.percorso)
    AND NOT EXISTS (SELECT 1 FROM seguiti x WHERE x.impronta = s.impronta AND (x.ignorato = 1 OR x.percorso < s.percorso))";

fn folders(c: &Connection) -> Res<Vec<String>> { Ok(db::setting(c, FOLDERS)?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()) }
fn within(p: &str, dir: &str) -> bool { Path::new(p).starts_with(dir) && !Path::new(p).components().any(|c| c == std::path::Component::ParentDir) }
/// The new files of the folders followed now: a path that got into the list in any other way is as if it were not there.
fn fresh(c: &Connection) -> Res<Vec<String>> {
    let all = folders(c)?;
    Ok(rows(c, &format!("SELECT s.percorso {NEW} ORDER BY s.percorso"), &[])?.into_iter().filter_map(|x| x["percorso"].as_str().map(String::from)).filter(|p| all.iter().any(|f| within(p, f))).collect())
}
/// Leaves of the list only what the files set aside hold, under a name that is no path: the rest is of this computer, or of another.
pub fn strip(c: &Connection) -> Res<()> {
    if c.query_row("SELECT count(*) FROM sqlite_master WHERE name = 'seguiti'", [], |r| r.get::<_, i64>(0))? == 0 { return Ok(()); }
    let off = rows(c, "SELECT DISTINCT impronta FROM seguiti WHERE ignorato = 1", &[])?;
    c.execute("DELETE FROM seguiti", [])?;
    for p in off.iter().filter_map(|x| x["impronta"].as_str()).filter(|p| p.len() == 32 && p.bytes().all(|b| b.is_ascii_hexdigit())) {
        c.execute("INSERT INTO seguiti (percorso, dimensione, modificato, impronta, ignorato) VALUES (?, 0, 0, ?, 1)", params![format!("{SET_ASIDE}{p}"), p])?;
    }
    Ok(())
}

fn state(app: &App) -> Res<Value> {
    let c = app.db();
    let all = folders(&c)?;
    let there: Vec<bool> = all.iter().map(|f| Path::new(f).is_dir()).collect();
    // with its disk away a whole folder is missing, and that is another thing
    let lost: Vec<Value> = rows(&c, "SELECT d.id, d.libro_id, d.nome, d.posto AS percorso, l.titolo FROM digitali d JOIN libri l ON l.id = d.libro_id WHERE d.collegato = 1 AND l.deleted_at IS NULL ORDER BY l.ordine_titolo, d.id", &[])?.into_iter()
        .filter(|x| { let p = x["percorso"].as_str().unwrap_or(""); all.iter().zip(&there).any(|(f, t)| *t && within(p, f)) && !Path::new(p).is_file() }).collect();
    let n = |sql: &str| c.query_row(sql, [], |r| r.get::<_, i64>(0));
    Ok(json!({ "cartelle": all.iter().zip(&there).map(|(f, t)| json!({ "percorso": f, "raggiungibile": t })).collect::<Vec<_>>(), "nuovi": fresh(&c)?.len(), "ignorati": n("SELECT count(DISTINCT impronta) FROM seguiti WHERE ignorato = 1")?, "mancanti": lost, "lette": db::setting(&c, LAST)? }))
}

fn choose(app: &App, list: &Value) -> Res<Value> {
    let had = folders(&app.db())?;
    let mut all: Vec<String> = vec![];
    for f in list.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::trim) {
        // one whose disk is away stays in the list
        let p = if had.iter().any(|h| h == f) { f.to_string() } else {
            if !crate::markdown::good_folder(app, f) { return Err(Error::new(422, "Scegli una cartella che esiste, fuori da quella dei dati.").with(json!({ "field": "cartella" }))); }
            digital::real(Path::new(f))?.to_str().ok_or_else(|| Error::new(422, "Il nome del file contiene caratteri non validi: cambialo e riprova."))?.to_string()
        };
        if all.iter().any(|a| within(&p, a)) { return Err(Error::new(409, "Questa cartella è già seguita.").with(json!({ "field": "cartella" }))); }
        all.retain(|a| !within(a, &p));
        all.push(p);
    }
    if all.len() > MOST { return Err(Error::new(409, "Ci sono già troppe cartelle seguite.")); }
    let c = app.db();
    db::set_setting(&c, FOLDERS, &json!(all).to_string())?;
    forget(&c, |p| !all.iter().any(|f| within(p, f)))?;
    drop(c);
    state(app)
}
/// Takes off the list the files for which `gone` says so. One set aside is remembered by what it holds, wherever it is.
fn forget(c: &Connection, gone: impl Fn(&str) -> bool) -> Res<()> {
    for x in rows(c, "SELECT percorso FROM seguiti WHERE ignorato = 0", &[])? { let p = x["percorso"].as_str().unwrap_or(""); if gone(p) { c.execute("DELETE FROM seguiti WHERE percorso = ?", [p])?; } }
    Ok(())
}

/// The files of a folder that could be books, with their size and when they changed. Links are not followed: they could go round for ever.
fn walk(root: &Path, left: &mut usize, out: &mut HashMap<String, (i64, i64)>) {
    let mut todo = vec![(root.to_path_buf(), 0)];
    while let Some((dir, deep)) = todo.pop() {
        for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if *left == 0 { return; }
            *left -= 1;
            let (Ok(kind), name) = (f.file_type(), f.file_name().to_string_lossy().to_lowercase()) else { continue };
            if name.starts_with('.') { continue; }
            if kind.is_dir() { if deep < DEEP { todo.push((f.path(), deep + 1)); } continue; }
            if !kind.is_file() || !name.rsplit_once('.').is_some_and(|(_, e)| e == "azw" || ebook::FORMATS.iter().any(|x| x.0 == e)) { continue; }
            let (Ok(m), Some(p)) = (f.metadata(), f.path().to_str().map(String::from)) else { continue };
            let when = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64);
            if m.len() > 0 { out.insert(p, (m.len() as i64, when)); }
        }
    }
}

/// Goes through the folders. What was seen already and has not changed is not opened again.
pub fn scan(app: &App) -> Res<Value> {
    let all = folders(&app.db())?;
    if all.is_empty() { return Ok(json!({ "finito": true, "nuovi": 0, "spostati": 0, "letti": 0, "troppi": false })); }
    let (mut left, mut seen, mut read) = (NAMES, HashMap::new(), 0);
    let there: Vec<&String> = all.iter().filter(|f| Path::new(f).is_dir()).collect();
    for f in &there { walk(Path::new(f), &mut left, &mut seen); }
    let known: HashMap<String, (i64, i64)> = rows(&app.db(), "SELECT percorso, dimensione, modificato FROM seguiti", &[])?.into_iter().map(|x| (x["percorso"].as_str().unwrap_or("").to_string(), (x["dimensione"].as_i64().unwrap_or(0), x["modificato"].as_i64().unwrap_or(0)))).collect();
    // to walk a slow disk may take long: who asks goes on only as long as something is read
    let (start, mut end) = (Instant::now(), true);
    for (p, (size, when)) in seen.iter().filter(|(p, x)| known.get(*p) != Some(x)) {
        if read > 0 && start.elapsed() > TURN { end = false; break; }
        // one that cannot be read now is tried again the next time
        let Ok((print, _)) = digital::print_of(Path::new(p)) else { continue };
        let c = app.db();
        c.execute("INSERT INTO seguiti (percorso, dimensione, modificato, impronta) VALUES (?1, ?2, ?3, ?4) ON CONFLICT DO UPDATE SET dimensione = ?2, modificato = ?3, impronta = ?4, ignorato = 0", params![p, size, when, print])?;
        // somebody has corrected a linked file: it is still the same one
        c.execute("UPDATE main.digitali SET impronta = ?, dimensione = ? WHERE collegato = 1 AND posto = ? AND impronta <> ?", params![print, size, p, print])?;
        read += 1;
    }
    let mut moved = 0;
    if end {
        let c = app.db();
        // of a folder cut short, or on a disk that is away, nothing is known
        if left > 0 { forget(&c, |p| there.iter().any(|f| within(p, f)) && !seen.contains_key(p))?; }
        for x in rows(&c, "SELECT id, posto, impronta, formato FROM digitali WHERE collegato = 1", &[])? {
            let (old, k) = (x["posto"].as_str().unwrap_or(""), x["formato"].as_str().unwrap_or(""));
            // a file on a disk that is away is not one that has moved
            if !there.iter().any(|f| within(old, f)) || Path::new(old).is_file() { continue; }
            for new in rows(&c, "SELECT percorso FROM seguiti WHERE impronta = ? ORDER BY percorso", &[Sql::Text(x["impronta"].as_str().unwrap_or("").into())])? {
                let new = new["percorso"].as_str().unwrap_or("");
                if !seen.contains_key(new) || !ebook::kind(Path::new(new), new).is_ok_and(|n| n == k) { continue; }
                c.execute("UPDATE main.digitali SET posto = ? WHERE id = ?", params![new, x["id"].as_i64()])?;
                moved += 1;
                break;
            }
        }
        db::set_setting(&c, LAST, &chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string())?;
    }
    let new = fresh(&app.db())?.len();
    Ok(json!({ "finito": end, "nuovi": new, "spostati": moved, "letti": read, "troppi": left == 0 }))
}

/// Some of the new files, as they would be in the library. One that cannot be read says why, and can be set aside.
fn new(app: &App, after: &str) -> Res<Value> {
    let (list, all) = { let c = app.db(); (fresh(&c)?, folders(&c)?) };
    let paths: Vec<PathBuf> = list.into_iter().filter(|p| p.as_str() > after).take(PAGE + 1).map(PathBuf::from).collect();
    let items: Vec<Value> = paths.iter().take(PAGE).map(|p| {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        // a folder may have become, since then, a link to another place
        let here = digital::real(p).is_ok_and(|x| x.to_str().is_some_and(|x| all.iter().any(|f| within(x, f))));
        let mut v = if here { digital::proposal(app, p, &name) } else { Err(Error::new(404, "File non trovato: è stato spostato o il disco non è collegato.")) }.unwrap_or_else(|e| json!({ "nome": name, "errore": e.msg }));
        v["percorso"] = json!(p);
        v
    }).collect();
    Ok(json!({ "items": items, "altri": paths.len() > PAGE }))
}

pub fn route(app: &App, m: &str, p: &[&str], r: &Req) -> Res<Value> {
    match (m, p) {
        ("GET", []) => state(app),
        ("PUT", []) => choose(app, &r.json()?["cartelle"]),
        ("POST", ["scan"]) => scan(app),
        ("GET", ["new"]) => new(app, r.q("dopo")),
        ("POST", ["ignore"]) => {
            let c = app.db();
            for x in r.json()?["percorsi"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                // read_dir uses native separators even when the caller supplied a mixed Windows path.
                #[cfg(windows)]
                let x = x.replace('/', "\\");
                c.execute("UPDATE seguiti SET ignorato = 1 WHERE percorso = ?", [x])?;
            }
            Ok(json!({}))
        }
        ("DELETE", ["ignore"]) => { let c = app.db(); c.execute("DELETE FROM seguiti WHERE substr(percorso, 1, ?) = ?", params![SET_ASIDE.len() as i64, SET_ASIDE])?; c.execute("UPDATE seguiti SET ignorato = 0", [])?; Ok(json!({})) }
        _ => Err(digital::gone()),
    }
}
