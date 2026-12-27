//! Copies of the library kept next to it, so that a change that went wrong, or a damaged file, can be taken back.
//!
//! A copy holds the database without the personal keys. The covers are not repeated: a picture that a copy still
//! names stays in its folder until no copy needs it.
use crate::{catalog, db, digital, exchange, App, Error, Res};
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

/// Makes a copy, unless there is nothing to lose or one was just made for the same reason. Gives its name.
pub fn make(app: &App, c: &Connection, why: &str) -> Res<Option<String>> {
    if c.query_row("SELECT (SELECT count(*) FROM main.libri) + (SELECT count(*) FROM archivio_unita) + (SELECT count(*) FROM emeroteca_testate) + (SELECT count(*) FROM emeroteca_articoli)", [], |r| r.get::<_, i64>(0))? == 0 {
        return Ok(None);
    }
    let now = chrono::Local::now().naive_local();
    if let Some(last) = all(&app.dir).into_iter().find(|x| x.why == why) {
        // twenty authors deleted in a row want one copy, the one before the first
        let row = ["modifica", "unione", "eliminazione", "cestino"].contains(&why) && (0..120).contains(&(now - last.at).num_seconds());
        let today = why == DAILY && last.at.date() == now.date();
        if row || today { return Ok(Some(last.name)); }
    }
    let name = write(&app.dir, c, why)?;
    rotate(app, c);
    Ok(Some(name))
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
    let one = |x: Copy| {
        let p = app.dir.join(DIR).join(&x.name);
        let n: Option<i64> = open(&p).and_then(|c| Ok(c.query_row("SELECT count(*) FROM libri WHERE deleted_at IS NULL", [], |r| r.get(0))?)).ok();
        json!({ "nome": x.name, "quando": x.at.format("%Y-%m-%dT%H:%M:%S").to_string(), "motivo": x.why, "libri": n })
    };
    json!({ "items": all(&app.dir).into_iter().map(one).collect::<Vec<_>>() })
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

/// A file that goes when it is no longer needed.
pub struct Temp(pub PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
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
pub fn folder(app: &App) -> Res<Option<PathBuf>> {
    Ok(db::setting(&app.db(), "cartella_copie")?.filter(|s| !s.is_empty()).map(PathBuf::from))
}

/// Writes the whole library, covers included, in the chosen folder. Without `now`, only if a week has passed.
pub fn external(app: &App, now: bool) -> Res<Value> {
    let Some(to) = folder(app)? else {
        return if now { Err(Error::new(422, "Scegli prima una cartella.")) } else { Ok(json!({ "file": null })) };
    };
    let today = chrono::Local::now().date_naive();
    let last = db::setting(&app.db(), "ultima_copia_esterna")?.and_then(|s| s.parse::<chrono::NaiveDate>().ok());
    // a date in the future is a clock that was wrong: do not wait for it
    if !now && last.is_some_and(|d| (0..7).contains(&(today - d).num_days())) {
        return Ok(json!({ "file": null }));
    }
    if !to.is_dir() {
        return Err(Error::new(422, "La cartella delle copie non è raggiungibile.").with(json!({ "detail": to.display().to_string() })));
    }
    let file = to.join(format!("{EXTERNAL}{today}.zip"));
    // the digital files never change under their name: beside the copies there is one of each, not one for every week
    let whole = digital::in_copies(&app.db())?;
    if whole { exchange::mirror(app, &to.join(digital::DIR))?; }
    exchange::backup_with(app, &file, false)?;
    let c = app.db();
    for k in ["ultima_copia_esterna", "ultimo_backup"] { db::set_setting(&c, k, &catalog::today())?; }
    drop(c);
    // only files this program wrote, by their exact name
    let mut mine: Vec<String> = std::fs::read_dir(&to)?.flatten().map(|f| f.file_name().to_string_lossy().into_owned())
        .filter(|n| n.strip_prefix(EXTERNAL).and_then(|n| n.strip_suffix(".zip")).is_some_and(catalog::is_date)).collect();
    mine.sort();
    for old in mine.iter().rev().skip(WEEKS) { let _ = std::fs::remove_file(to.join(old)); }
    Ok(json!({ "file": file.display().to_string() }))
}
