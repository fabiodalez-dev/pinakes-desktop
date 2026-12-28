//! Copies of the library kept next to it, so that a change that went wrong, or a damaged file, can be taken back.
//!
//! A copy holds the database without the personal keys. The covers are not repeated: a picture that a copy still
//! names stays in its folder until no copy needs it.
use crate::{catalog, db, digital, exchange, sealed, App, Error, Res};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::{collections::HashSet, path::{Path, PathBuf}, time::{Duration, SystemTime}};

const DIR: &str = "copie";
/// Copies of the first change of a day, then one a week.
const DAYS: usize = 7;
const WEEKS: usize = 4;
/// Copies kept for each kind of change that cannot be undone.
const BEFORE: usize = 5;
const DAILY: &str = "giornaliera";
const EXTERNAL: &str = "pinakes-automatica-";
/// Where the outcomes of the verifications are kept: a setting of this computer (exchange::KEYS).
const CHECKS: &str = "copie_verifica";
/// When the newest copy that reads back was made longer ago than these days, it is said to be old.
pub const OLD: i64 = 14;
/// The kinds of copy, as the outcomes name them: beside the library, in the folder chosen for the week, saved by hand.
const KEPT: &str = "automatica";
const OUT: &str = "esterna";
const HAND: &str = "mano";

struct Copy {
    name: String,
    at: chrono::NaiveDateTime,
    why: String,
}

/// The copies in the folder, the newest first.
fn all(dir: &Path) -> Vec<Copy> {
    let mut v: Vec<Copy> = std::fs::read_dir(dir.join(DIR)).into_iter().flatten().flatten().filter_map(|f| {
        let name = f.file_name().to_string_lossy().into_owned();
        let m = re!(r"\A(\d{8}-\d{6})-([a-z]{1,20})\.db\z").captures(&name)?;
        let at = chrono::NaiveDateTime::parse_from_str(&m[1], "%Y%m%d-%H%M%S").ok()?;
        let why = m[2].to_string();
        Some(Copy { name, at, why })
    }).collect();
    v.sort_by(|a, b| (b.at, &b.name).cmp(&(a.at, &a.name)));
    v
}

/// Writes the library without its keys. `to` must not exist.
pub fn clean(c: &Connection, to: &Path) -> Res<()> {
    // it makes the tables again by their names, which the views of whoever is asking would take
    let seen = crate::readers::views(c)?;
    if let Some(w) = seen { crate::readers::see(c, crate::readers::ALL)?; let done = c.execute("VACUUM INTO ?", [to.to_string_lossy()]); crate::readers::see(c, w)?; done?; } else { c.execute("VACUUM INTO ?", [to.to_string_lossy()])?; }
    // a copy ends up on sticks and in clouds: the personal keys stay in this computer
    let copy = Connection::open(to)?;
    copy.execute(&format!("DELETE FROM impostazioni WHERE {}", exchange::of_here()), [])?;
    // and so does what is in the folders of this computer
    crate::followed::strip(&copy)?;
    crate::news::strip(&copy)?;
    crate::digital::own_originals(&copy)?;
    copy.execute_batch("VACUUM")?;
    Ok(())
}

/// What every library begins with: the settings, the kinds of item and the genres the program comes with.
const GIVEN: [&str; 3] = ["impostazioni", "tipi", "generi"];
/// Whether somebody has put anything in: an item, and as well a person, a shelf, a tag, what a friend lent.
/// The tables are asked by name, so that one added tomorrow counts without anybody remembering it here.
fn anything(c: &Connection) -> Res<bool> {
    let tables: Vec<String> = c.prepare("SELECT name FROM main.sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    for t in tables.iter().filter(|t| !GIVEN.contains(&t.as_str())) {
        if c.query_row(&format!("SELECT EXISTS (SELECT 1 FROM main.\"{t}\")"), [], |r| r.get(0))? { return Ok(true); }
    }
    // a kind of item of one's own is somebody's work too
    Ok(c.query_row("SELECT EXISTS (SELECT 1 FROM main.tipi WHERE di_serie = 0)", [], |r| r.get(0))?)
}

/// Makes a copy, unless there is nothing to lose or one was just made for the same reason. Gives its name.
pub fn make(app: &App, c: &Connection, why: &str) -> Res<Option<String>> {
    if !anything(c)? {
        return Ok(None);
    }
    let now = chrono::Local::now().naive_local();
    if let Some(last) = all(&app.dir).into_iter().find(|x| x.why == why) {
        // twenty authors deleted in a row want one copy, the one before the first
        let row = ["modifica", "unione", "eliminazione", "cestino"].contains(&why) && (0..120).contains(&(now - last.at).num_seconds());
        let today = why == DAILY && last.at.date() == now.date();
        if row || today { return Ok(Some(last.name)); }
    }
    // a copy that could not be made, or does not read back, is said until one succeeds
    let name = write(&app.dir, c, why).and_then(|n| checked(app, c, n, why)).inspect_err(|e| failed(c, KEPT, e))?;
    rotate(app, c);
    Ok(Some(name))
}

/// Reads a copy just made, as a restore would. One that does not read back is thrown away and made again, once; if
/// that one is bad too there is no copy and it is an error: what cannot be undone does not go on as if there were one.
fn checked(app: &App, c: &Connection, name: String, why: &str) -> Res<String> {
    let mut name = name;
    for again in [false, true] {
        if again { name = write(&app.dir, c, why)?; }
        let file = app.dir.join(DIR).join(&name);
        let found = match crate::verify::kept(app, &file) {
            Ok(v) => v,
            // the verification itself could not be done, for want of room: the copy stays, and is not said to be good
            Err(e) => { app.log(&format!("copy {name} not verified: {} {}", e.msg, e.data)); return Ok(name); }
        };
        if found["ok"] == true { note(app, c, &name, KEPT, &made(&name), &found)?; return Ok(name); }
        app.log(&format!("copy {name} does not read back: {} {}", found["errore"], found["dettaglio"]));
        let _ = std::fs::remove_file(&file);
    }
    Err(Error::new(500, "La copia di sicurezza appena fatta non si rilegge. Controlla il disco."))
}

/// When a copy beside the library was made, from its name.
fn made(name: &str) -> String {
    chrono::NaiveDateTime::parse_from_str(name.get(..15).unwrap_or(""), "%Y%m%d-%H%M%S").map(|d| d.format("%Y-%m-%dT%H:%M:%S").to_string()).unwrap_or_default()
}
fn now() -> String { chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string() }

// ---- what is known of the copies ----------------------------------------------

fn record(c: &Connection) -> Value {
    let mut v = db::setting(c, CHECKS).ok().flatten().and_then(|s| serde_json::from_str::<Value>(&s).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}));
    for k in ["esiti", "fallite"] { if !v[k].is_object() { v[k] = json!({}); } }
    v
}

/// Keeps the outcome of a verification under the name of the copy, and forgets those of the copies that are gone.
/// `at`: when the copy was made. A good copy made after one of its kind failed ends what was said of that one: reading
/// an older copy again does not, because the copy that was wanted is still not there.
fn note(app: &App, c: &Connection, name: &str, kind: &str, at: &str, found: &Value) -> Res<()> {
    let mut rec = record(c);
    let mut one = found.clone();
    one["tipo"] = json!(kind);
    one["fatta"] = json!(at);
    if kind == HAND { one["file"] = json!(name); rec["mano"] = one; } else { rec["esiti"][name] = one; }
    if found["ok"] == true { if let Some(f) = rec["fallite"].as_object_mut() { if f.get(kind).is_some_and(|x| x["quando"].as_str().unwrap_or("") <= at) { f.remove(kind); } } }
    let kept: HashSet<String> = all(&app.dir).into_iter().map(|x| x.name).collect();
    // a folder that is not reachable now still holds what was verified in it
    let out = folder_of(c)?;
    if let Some(m) = rec["esiti"].as_object_mut() {
        m.retain(|k, v| if v["tipo"] == OUT { out.as_ref().is_some_and(|d| !d.is_dir() || d.join(k).is_file()) } else { kept.contains(k) });
    }
    db::set_setting(c, CHECKS, &rec.to_string())
}

/// Says that a copy of this kind could not be made, or does not read back, until one of its kind succeeds.
fn failed(c: &Connection, kind: &str, e: &Error) {
    let mut rec = record(c);
    rec["fallite"][kind] = json!({ "quando": now(), "errore": e.msg, "dettaglio": e.data["detail"] });
    let _ = db::set_setting(c, CHECKS, &rec.to_string());
}

/// The copy somebody saved by hand, read again when it was written: where it went and what it holds.
pub fn by_hand(app: &App, file: &str, found: &Value) -> Res<()> {
    note(app, &app.db(), file, HAND, &now(), found)
}

/// Whether the copies can be counted on, from what the verifications found: nothing is read from the disk.
///
/// `stato` is "ok" when the newest copy that reads back was made within `OLD` days; "vecchia" when it is older;
/// "fallita" when a copy could not be made, or one made after the newest good one does not read back; "nessuna"
/// when no copy has been verified yet. `avviso` is the sentence for whoever has to be told, in Italian as every text
/// of the core, null when there is nothing to tell; `errore` says what failed. `ultima` is the newest good copy:
/// `nome`, `tipo` ("automatica", "esterna", "mano"), `fatta` and `verificata` (local time), `libri`, `cifrata`.
/// `giorni`: how many days ago it was made.
/// `quando`: when what failed did, for who says it once and then again after a while.
pub fn health(c: &Connection) -> Res<Value> {
    let rec = record(c);
    let at = |v: &Value| v["fatta"].as_str().unwrap_or("").to_string();
    // once the folder of the week is given up, what happened there is no longer a copy to count on, nor one to miss
    let weekly = folder_of(c)?.is_some();
    let every: Vec<(&str, &Value)> = rec["esiti"].as_object().into_iter().flatten().filter(|(_, v)| weekly || v["tipo"] != OUT).map(|(k, v)| (k.as_str(), v)).chain(rec["mano"].as_object().map(|_| ("", &rec["mano"]))).collect();
    let good = every.iter().filter(|(_, v)| v["ok"] == true).max_by_key(|(_, v)| at(v));
    let bad = every.iter().filter(|(_, v)| v["ok"] == false && good.is_none_or(|(_, g)| at(v) > at(g))).max_by_key(|(_, v)| at(v));
    let lost = rec["fallite"].as_object().and_then(|f| f.iter().filter(|(k, _)| weekly || k.as_str() != OUT).map(|(_, v)| v).max_by_key(|v| v["quando"].as_str().unwrap_or("").to_string()));
    let days = good.and_then(|(_, v)| chrono::NaiveDateTime::parse_from_str(&at(v), "%Y-%m-%dT%H:%M:%S").ok()).map(|d| (chrono::Local::now().date_naive() - d.date()).num_days().max(0));
    let last = good.map(|(k, v)| json!({ "nome": if k.is_empty() { v["file"].clone() } else { json!(k) }, "tipo": v["tipo"], "fatta": v["fatta"], "verificata": v["quando"], "libri": v["conteggi"]["libri"], "cifrata": v["cifrata"] == true }));
    let wrong = lost.or(bad.map(|(_, v)| *v));
    let mut told = if wrong.is_some() { json!({ "stato": "fallita", "avviso": "L’ultima copia di sicurezza non è riuscita." }) }
        else if good.is_none() { json!({ "stato": "nessuna", "avviso": null }) }
        else if days.is_some_and(|d| d > OLD) { json!({ "stato": "vecchia", "avviso": "L’ultima copia verificata ha più di 14 giorni." }) }
        else { json!({ "stato": "ok", "avviso": null }) };
    told["errore"] = wrong.map_or(Value::Null, |v| v["errore"].clone());
    told["quando"] = wrong.map_or(Value::Null, |v| v["quando"].clone());
    told["giorni"] = json!(days);
    told["limite"] = json!(OLD);
    told["ultima"] = json!(last);
    Ok(told)
}

/// Verifies a copy as a restore would open it: the newest one, or the one of that name, beside the library or in the
/// folder of the week. `given`: the passphrase of a sealed one, when it is not the one kept here.
/// One that is found bad is made again at once, and the answer says so.
pub fn verify(app: &App, name: Option<&str>, given: Option<&str>) -> Res<Value> {
    if name.is_none_or(str::is_empty) {
        let c = app.db();
        if record(&c)["fallite"][KEPT].is_null() {
            // asked for the newest: the one of today, made now if this day has none yet
            make(app, &c, DAILY)?;
        } else if anything(&c)? {
            // one could not be made: reading an older one again would not make up for it, so another is made now
            write(&app.dir, &c, "verifica").and_then(|n| checked(app, &c, n, "verifica")).inspect_err(|e| failed(&c, KEPT, e))?;
            rotate(app, &c);
        }
    }
    let kept = all(&app.dir);
    let (out, stored) = { let c = app.db(); (folder_of(&c)?.filter(|d| d.is_dir()), word(&c)?) };
    let outs = out.as_deref().map(outside).unwrap_or_default();
    let name = match name.filter(|n| !n.is_empty()).map(String::from).or_else(|| kept.first().map(|x| x.name.clone())).or_else(|| outs.first().cloned()) {
        Some(n) => n,
        // a library with nothing in it has no copy, and none to make: there is nothing to say of it
        None => return Ok(json!({ "nome": null, "tipo": null, "esito": null, "salute": health(&app.db())? })),
    };
    let (found, kind, at) = if kept.iter().any(|x| x.name == name) {
        (crate::verify::kept(app, &app.dir.join(DIR).join(&name))?, KEPT, made(&name))
    } else if let Some(d) = out.as_ref().filter(|_| outs.contains(&name)) {
        let word = given.filter(|w| !w.is_empty()).map(String::from).or(stored);
        (crate::verify::file(app, &d.join(&name), word.as_deref())?, OUT, written(app, d, &name))
    } else {
        return Err(Error::new(404, "Elemento non trovato."));
    };
    note(app, &app.db(), &name, kind, &at, &found)?;
    let mut v = json!({ "nome": name, "tipo": kind, "esito": found });
    if v["esito"]["ok"] == false {
        app.log(&format!("copy {name} does not read back: {} {}", v["esito"]["errore"], v["esito"]["dettaglio"]));
        // a copy that does not read back is no copy: another is made at once
        let again = match &out {
            Some(d) if kind == OUT => write_out(app, d).map(|w| w["nome"].clone()).inspect_err(|e| failed(&app.db(), OUT, e)),
            _ => { let c = app.db(); write(&app.dir, &c, "verifica").and_then(|n| checked(app, &c, n, "verifica")).map(|n| json!(n)).inspect_err(|e| failed(&c, KEPT, e)) }
        };
        match again { Ok(n) => v["rifatta"] = n, Err(e) => v["non_rifatta"] = json!(e.msg) }
    }
    v["salute"] = health(&app.db())?;
    Ok(v)
}

/// Writes a copy whatever the ones already there.
pub fn write(dir: &Path, c: &Connection, why: &str) -> Res<String> {
    std::fs::create_dir_all(dir.join(DIR))?;
    let name = format!("{}-{why}.db", chrono::Local::now().format("%Y%m%d-%H%M%S"));
    let (to, tmp) = (dir.join(DIR).join(&name), dir.join(DIR).join(format!("{name}.tmp")));
    if to.exists() { return Ok(name); }
    let _ = std::fs::remove_file(&tmp);
    if let Err(e) = clean(c, &tmp).and_then(|_| Ok(std::fs::rename(&tmp, &to)?)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(name)
}

/// Throws away the copies that are too many, then the pictures nobody names any more.
fn rotate(app: &App, c: &Connection) {
    use chrono::Datelike;
    let (mut days, mut weeks, mut kinds) = (0, HashSet::new(), std::collections::HashMap::<String, usize>::new());
    for x in all(&app.dir) {
        let keep = if x.why != DAILY {
            let n = kinds.entry(x.why.clone()).or_default();
            *n += 1;
            *n <= BEFORE
        } else if days < DAYS {
            days += 1;
            true
        } else {
            let w = x.at.iso_week();
            weeks.len() < WEEKS && weeks.insert((w.year(), w.week()))
        };
        if !keep { let _ = std::fs::remove_file(app.dir.join(DIR).join(&x.name)); }
    }
    if let Err(e) = sweep(app, c) { app.log(&format!("covers not swept: {} {}", e.msg, e.data)); }
}

/// The columns that hold the name of a file in the folder of the covers.
pub const PICTURES: [(&str, &str); 11] = [("editori", "logo"), ("libri", "copertina"), ("foto", "file"), ("archivio_file", "file"), ("autori", "ritratto"), ("allegati", "file"), ("persone", "foto"),
    ("emeroteca_testate", "logo"), ("emeroteca_fascicoli", "copertina"), ("emeroteca_fascicoli", "pdf"), ("emeroteca_articoli", "pdf")];

fn covers(c: &Connection, into: &mut HashSet<String>) -> Res<()> {
    for (t, col) in PICTURES {
        // the copies of the first versions have neither photographs nor archives, nor people, nor portraits
        if c.query_row("SELECT count(*) FROM pragma_table_info(?) WHERE name = ?", [t, col], |r| r.get::<_, i64>(0))? == 0 { continue; }
        for n in c.prepare(&format!("SELECT {col} FROM main.{t} WHERE {col} IS NOT NULL"))?.query_map([], |r| r.get::<_, String>(0))? { into.insert(n?); }
    }
    Ok(())
}

/// The pictures the books of a library name.
pub fn covers_of(c: &Connection) -> Res<HashSet<String>> {
    let mut v = HashSet::new();
    covers(c, &mut v)?;
    Ok(v)
}

/// The pictures the copies name. It fails if one of them cannot be read.
pub fn named(app: &App) -> Res<HashSet<String>> {
    let mut v = HashSet::new();
    for x in all(&app.dir) { covers(&open(&app.dir.join(DIR).join(&x.name))?, &mut v)?; }
    Ok(v)
}

/// Shows each copy to `see`. It fails if one of them cannot be read.
pub fn each(app: &App, mut see: impl FnMut(&Connection) -> Res<()>) -> Res<()> {
    for x in all(&app.dir) { see(&open(&app.dir.join(DIR).join(&x.name))?)?; }
    Ok(())
}

fn sweep(app: &App, c: &Connection) -> Res<()> {
    let mut used = named(app)?;
    covers(c, &mut used)?;
    for f in std::fs::read_dir(app.dir.join("copertine"))?.flatten() {
        let old = f.metadata().and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|d| d > Duration::from_secs(3600));
        // a picture just written may belong to a book that is being saved
        if old && f.path().is_file() && !used.contains(&*f.file_name().to_string_lossy()) { crate::pictures::remove(app, &f.file_name().to_string_lossy()); }
    }
    digital::sweep(app, c)
}

fn open(p: &Path) -> Res<Connection> {
    Ok(Connection::open_with_flags(p, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?)
}

pub fn list(app: &App) -> Value {
    let (rec, out, sealed, state) = { let c = app.db(); (record(&c), folder_of(&c).ok().flatten(), word(&c).ok().flatten().is_some(), health(&c).unwrap_or(Value::Null)) };
    let one = |x: Copy| {
        let p = app.dir.join(DIR).join(&x.name);
        let n: Option<i64> = open(&p).and_then(|c| Ok(c.query_row("SELECT count(*) FROM libri WHERE deleted_at IS NULL", [], |r| r.get(0))?)).ok();
        json!({ "nome": x.name, "quando": x.at.format("%Y-%m-%dT%H:%M:%S").to_string(), "motivo": x.why, "libri": n, "verifica": rec["esiti"][&x.name] })
    };
    // the whole copies of the week, where they are: the newest first
    let there = out.as_deref().filter(|d| d.is_dir());
    let week: Vec<Value> = there.map(outside).unwrap_or_default().into_iter().map(|n| {
        let d = there.unwrap();
        json!({ "nome": n, "quando": written(app, d, &n), "byte": std::fs::metadata(d.join(&n)).map(|m| m.len()).unwrap_or(0), "cifrata": n.ends_with(sealed::END), "verifica": rec["esiti"][&n] })
    }).collect();
    json!({ "items": all(&app.dir).into_iter().map(one).collect::<Vec<_>>(), "esterne": week, "raggiungibile": out.is_none() || there.is_some(), "cifrate": sealed, "mano": rec["mano"], "salute": state })
}

/// Puts the library back as it was in one of the copies.
pub fn restore(app: &App, name: &str) -> Res<Value> {
    let _one = app.files();
    let x = all(&app.dir).into_iter().find(|x| x.name == name).ok_or_else(|| Error::new(404, "Elemento non trovato."))?;
    // opening may change the file, and a copy stays what it was
    let tmp = Temp(app.dir.join("copia-da-ripristinare.tmp"));
    std::fs::copy(app.dir.join(DIR).join(&x.name), &tmp.0)?;
    let src = db::open_existing(&tmp.0)?;
    exchange::replace(app, &src)
}

/// A file that goes when it is no longer needed, with what a library opened in it leaves beside.
pub struct Temp(pub PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        for end in ["-wal", "-shm", "-journal"] {
            let mut beside = self.0.as_os_str().to_owned();
            beside.push(end);
            let _ = std::fs::remove_file(beside);
        }
    }
}

// ---- a library that does not open --------------------------------------------

/// When the newest copy that can be read was made, and in which language the library was used.
pub fn latest(dir: &Path) -> Option<(String, String)> {
    all(dir).into_iter().find_map(|x| {
        let c = open(&dir.join(DIR).join(&x.name)).ok()?;
        let sound: String = c.query_row("PRAGMA integrity_check", [], |r| r.get(0)).ok()?;
        let l = db::setting(&c, "lingua").ok()?.unwrap_or_default();
        (sound == "ok").then(|| (x.at.format("%Y-%m-%d %H:%M").to_string(), l))
    })
}

/// Puts the newest sound copy in place of a library that cannot be opened. The damaged file is kept aside.
pub fn rescue(dir: &Path) -> Res<()> {
    let live = dir.join("biblioteca.db");
    let tmp = Temp(dir.join("biblioteca-recuperata.tmp"));
    for x in all(dir) {
        let _ = std::fs::remove_file(&tmp.0);
        let good = std::fs::copy(dir.join(DIR).join(&x.name), &tmp.0).map_err(Error::from).and_then(|_| db::open_existing(&tmp.0));
        let Ok(c) = good else { continue };
        // the keys are not in the copies: they are taken from the damaged file if it still gives them
        for (k, v) in keys(&live) { db::set_setting(&c, &k, &v)?; }
        crate::readers::orphans(&c)?;
        c.close().map_err(|(_, e)| e)?;
        let aside = format!("biblioteca-danneggiata-{}.db", chrono::Local::now().format("%Y%m%d-%H%M%S"));
        for end in ["", "-wal", "-shm"] {
            let from = dir.join(format!("biblioteca.db{end}"));
            if from.exists() { std::fs::rename(from, dir.join(format!("{aside}{end}")))?; }
        }
        std::fs::rename(&tmp.0, &live)?;
        crate::log(dir, &format!("library damaged: put back {}, the damaged file is {aside}", x.name));
        return Ok(());
    }
    Err(Error::new(500, "Nessuna copia si può leggere."))
}

fn keys(damaged: &Path) -> Vec<(String, String)> {
    let read = || -> Res<Vec<(String, String)>> {
        let c = open(damaged)?;
        let mut st = c.prepare(&format!("SELECT chiave, valore FROM impostazioni WHERE {}", exchange::of_here()))?;
        let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
        Ok(v)
    };
    read().unwrap_or_default()
}

// ---- a whole copy in a folder of one's choice ----------------------------------

/// The folder where whole copies go by themselves, if one was chosen.
pub fn folder(app: &App) -> Res<Option<PathBuf>> { folder_of(&app.db()) }
fn folder_of(c: &Connection) -> Res<Option<PathBuf>> {
    Ok(db::setting(c, "cartella_copie")?.filter(|s| !s.is_empty()).map(PathBuf::from))
}

/// The passphrase the copies of the week are sealed with, when they are. It stays on this computer (exchange::KEYS):
/// it protects from whoever reads that folder, not from whoever sits here.
fn word(c: &Connection) -> Res<Option<String>> {
    if db::setting(c, "copie_cifrate")?.as_deref() != Some("1") { return Ok(None); }
    Ok(db::setting(c, "copie_parola")?.filter(|w| !w.is_empty()))
}
/// Chooses it; an empty one takes it away, and from then on the copies of the week are written in clear again.
/// The copies already written stay as they are.
pub fn seal_with(app: &App, word: &str) -> Res<Value> {
    let c = app.db();
    if word.is_empty() {
        c.execute("DELETE FROM impostazioni WHERE chiave IN ('copie_cifrate', 'copie_parola')", [])?;
        return Ok(json!({ "cifrate": false }));
    }
    sealed::good(word)?;
    db::set_setting(&c, "copie_parola", word)?;
    db::set_setting(&c, "copie_cifrate", "1")?;
    Ok(json!({ "cifrate": true }))
}

/// The whole copies this program wrote in a folder, by their exact name, the newest first: sealed or not.
fn outside(to: &Path) -> Vec<String> {
    let mine = |n: &String| n.strip_prefix(EXTERNAL).map(|n| n.strip_suffix(sealed::END).unwrap_or(n)).and_then(|n| n.strip_suffix(".zip")).is_some_and(catalog::is_date);
    let mut v: Vec<String> = std::fs::read_dir(to).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).filter(mine).collect();
    v.sort_by(|a, b| b.cmp(a));
    v
}
/// When one of them was written: as the verification noted it, or as the disk says, or the day in its name.
fn written(app: &App, to: &Path, name: &str) -> String {
    let noted = record(&app.db())["esiti"][name]["fatta"].as_str().map(String::from);
    let disk = || std::fs::metadata(to.join(name)).and_then(|m| m.modified()).ok().map(|t| chrono::DateTime::<chrono::Local>::from(t).format("%Y-%m-%dT%H:%M:%S").to_string());
    noted.or_else(disk).unwrap_or_else(|| format!("{}T00:00:00", name.get(EXTERNAL.len()..EXTERNAL.len() + 10).unwrap_or("")))
}

/// Writes the whole library, covers included, in the chosen folder. Without `now`, only if a week has passed;
/// in between, the last copy written there is looked at again.
pub fn external(app: &App, now: bool) -> Res<Value> {
    let Some(to) = folder(app)? else {
        return if now { Err(Error::new(422, "Scegli prima una cartella.")) } else { Ok(json!({ "file": null })) };
    };
    let today = chrono::Local::now().date_naive();
    let last = db::setting(&app.db(), "ultima_copia_esterna")?.and_then(|s| s.parse::<chrono::NaiveDate>().ok());
    // a date in the future is a clock that was wrong: do not wait for it
    if !now && last.is_some_and(|d| (0..7).contains(&(today - d).num_days())) {
        return recheck(app, &to);
    }
    // a copy of the week that could not be written is said on the first page, until one is
    write_out(app, &to).inspect_err(|e| failed(&app.db(), OUT, e))
}

/// Between one week and the next: whether the last copy written there is still the file that was verified, and after
/// a week its whole reading again. One that is gone, or does not read back, is made again at once.
fn recheck(app: &App, to: &Path) -> Res<Value> {
    let idle = || Ok(json!({ "file": null }));
    if !to.is_dir() { return idle(); }
    let again = |app: &App| write_out(app, to).map(|mut v| { v["rifatta"] = json!(true); v }).inspect_err(|e| failed(&app.db(), OUT, e));
    let Some(name) = outside(to).into_iter().next() else { return again(app) };
    let (rec, stored) = { let c = app.db(); (record(&c)["esiti"][&name].clone(), word(&c)?) };
    let size = std::fs::metadata(to.join(&name)).map(|m| m.len()).unwrap_or(0);
    let read = rec["quando"].as_str().and_then(|s| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S").ok());
    let fresh = read.is_some_and(|d| (0..7).contains(&(chrono::Local::now().naive_local() - d).num_days()));
    if rec["byte"] == size && fresh { return idle(); }
    let found = match crate::verify::file(app, &to.join(&name), stored.as_deref()) {
        Ok(v) => v,
        // sealed with a passphrase that is no longer the one kept here: it cannot be judged
        Err(e) if sealed::asks(&e) => return idle(),
        Err(e) => return Err(e),
    };
    let at = written(app, to, &name);
    note(app, &app.db(), &name, OUT, &at, &found)?;
    if found["ok"] == true { return Ok(json!({ "file": null, "verificata": name })); }
    app.log(&format!("copy {name} does not read back: {} {}", found["errore"], found["dettaglio"]));
    again(app)
}

/// The copy of today in the folder, read again before it takes its name; then the old ones go.
fn write_out(app: &App, to: &Path) -> Res<Value> {
    if !to.is_dir() {
        return Err(Error::new(422, "La cartella delle copie non è raggiungibile.").with(json!({ "detail": to.display().to_string() })));
    }
    let today = chrono::Local::now().date_naive();
    let (word, whole) = { let c = app.db(); (word(&c)?, digital::in_copies(&c)?) };
    let (plain, shut) = (format!("{EXTERNAL}{today}.zip"), format!("{EXTERNAL}{today}.zip{}", sealed::END));
    let (name, twin) = if word.is_some() { (shut, plain) } else { (plain, shut) };
    let file = to.join(&name);
    // the digital files never change under their name: beside the copies there is one of each, not one for every week.
    // Beside a sealed copy they would be there in clear: they go inside it, every week
    if whole && word.is_none() { exchange::mirror(app, &to.join(digital::DIR))?; }
    let found = exchange::backup_sealed(app, &file, whole && word.is_some(), word.as_deref())?;
    let c = app.db();
    for k in ["ultima_copia_esterna", "ultimo_backup"] { db::set_setting(&c, k, &catalog::today())?; }
    // one copy for a day: the one written before in the other way gives its place to this one
    let _ = std::fs::remove_file(to.join(twin));
    note(app, &c, &name, OUT, &now(), &found)?;
    drop(c);
    // only files this program wrote, by their exact name
    for old in outside(to).iter().skip(WEEKS) { let _ = std::fs::remove_file(to.join(old)); }
    Ok(json!({ "file": file.display().to_string(), "nome": name, "esito": found }))
}
