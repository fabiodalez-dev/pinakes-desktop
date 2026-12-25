//! Opening, versioning and backing up the library file.
use crate::{Error, Res};
use rusqlite::{Connection, OptionalExtension};
use std::path::Path;

pub const VERSION: i64 = 1;

pub fn open(path: &Path) -> Res<Connection> {
    let broken = |d: String| Error::new(500, "La biblioteca è danneggiata.").with(serde_json::json!({ "danneggiata": true, "detail": d }));
    let c = Connection::open(path)?;
    let sound = c.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0));
    match sound {
        Ok(s) if s == "ok" => {}
        Ok(s) => return Err(broken(s)),
        Err(e) if matches!(e.sqlite_error_code(), Some(rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt)) => return Err(broken(e.to_string())),
        Err(e) => return Err(e.into()),
    }
    c.pragma_update(None, "journal_mode", "WAL")?;
    init(c)
}

/// A backup being restored: it must already be a sound library, never a new one.
pub fn open_existing(path: &Path) -> Res<Connection> {
    let bad = || Error::new(422, "Il file non è una copia di sicurezza di Pinakes Desktop.");
    let c = Connection::open(path).map_err(|_| bad())?;
    let sound: String = c.query_row("PRAGMA integrity_check", [], |r| r.get(0)).map_err(|_| bad())?;
    let v: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(|_| bad())?;
    if sound != "ok" || v < 1 {
        return Err(bad());
    }
    let c = init(c)?;
    // A crafted file could carry triggers, views or generated columns: only the schema of this program is taken.
    // A future migration must leave a library with the same schema as a new one.
    if schema(&c)? != schema(&init(Connection::open_in_memory()?)?)? {
        return Err(bad());
    }
    Ok(c)
}

fn schema(c: &Connection) -> Res<Vec<String>> {
    let mut st = c.prepare("SELECT type || ' ' || name || ' ' || tbl_name || ' ' || replace(coalesce(sql, ''), char(13), '') FROM sqlite_master WHERE NOT (type = 'table' AND name IN ('sqlite_stat1', 'sqlite_stat4')) ORDER BY 1")?;
    let all = st.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    Ok(all)
}

fn init(c: Connection) -> Res<Connection> {
    c.pragma_update(None, "foreign_keys", true)?;
    c.busy_timeout(std::time::Duration::from_secs(10))?;
    use rusqlite::functions::FunctionFlags as F;
    c.create_scalar_function("in_ordine", 1, F::SQLITE_UTF8 | F::SQLITE_DETERMINISTIC, |x| Ok(x.get::<Option<String>>(0)?.map(|s| crate::text::sort_key(&s, false))))?;
    c.create_scalar_function("parola", 2, F::SQLITE_UTF8 | F::SQLITE_DETERMINISTIC, |x| Ok(crate::search::begins_word(x.get_raw(0).as_str().unwrap_or(""), x.get_raw(1).as_str().unwrap_or(""))))?;
    let v: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if v > VERSION {
        return Err(Error::new(409, "Questa biblioteca è stata creata con una versione più recente di Pinakes Desktop. Aggiorna il programma."));
    }
    if v == 0 {
        let tables: i64 = c.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get(0))?;
        if tables > 0 {
            return Err(Error::new(409, "Il file non è una biblioteca di Pinakes Desktop."));
        }
        let tx = c.unchecked_transaction()?;
        tx.execute_batch(include_str!("schema.sql"))?;
        tx.pragma_update(None, "user_version", VERSION)?;
        tx.commit()?;
    }
    Ok(c)
}

pub fn setting(c: &Connection, k: &str) -> Res<Option<String>> {
    Ok(c.query_row("SELECT valore FROM impostazioni WHERE chiave = ?", [k], |r| r.get(0)).optional()?)
}

pub fn set_setting(c: &Connection, k: &str, v: &str) -> Res<()> {
    c.execute("INSERT INTO impostazioni (chiave, valore) VALUES (?, ?) ON CONFLICT DO UPDATE SET valore = excluded.valore", [k, v])?;
    Ok(())
}

/// First run: the genre tree Pinakes installs, in the chosen language.
pub fn seed_genres(c: &Connection, locale: &str) -> Res<()> {
    if c.query_row("SELECT count(*) FROM generi", [], |r| r.get::<_, i64>(0))? > 0 {
        return Ok(());
    }
    let all: serde_json::Value = serde_json::from_str(include_str!("../data/genres.json"))?;
    c.pragma_update(None, "defer_foreign_keys", true)?;
    let mut st = c.prepare("INSERT INTO generi (id, nome, parent_id) VALUES (?, ?, ?)")?;
    for g in all.get(locale).or(all.get("en")).and_then(|v| v.as_array()).into_iter().flatten() {
        st.execute((g[0].as_i64(), g[1].as_str(), g[2].as_i64()))?;
    }
    Ok(())
}
